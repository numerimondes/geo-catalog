//! Release-specific evidence, never a certification of geographic truth.
//! Preserve original coordinates and report consistency exceptions separately.

use crate::datasets::geography::{City, Result};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::File,
    io::{self, BufRead, BufReader},
    path::Path,
};
use zip::ZipArchive;

type Edge = (f64, f64, f64, f64);
type Ring = BTreeMap<i32, Vec<Edge>>;

struct Polygon {
    code: String,
    bounds: [f64; 4],
    rings: Vec<Ring>,
}

fn ring_index(points: &Value) -> Ring {
    let mut index = Ring::new();
    if let Some(points) = points.as_array() {
        for pair in points.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let edge = (
                a[0].as_f64().unwrap(),
                a[1].as_f64().unwrap(),
                b[0].as_f64().unwrap(),
                b[1].as_f64().unwrap(),
            );
            if edge.1 == edge.3 {
                continue;
            }
            let south = edge.1.min(edge.3).floor() as i32;
            let north = edge.1.max(edge.3).floor() as i32;
            for y in south..=north {
                index.entry(y).or_default().push(edge);
            }
        }
    }
    index
}

fn contains(ring: &Ring, x: f64, y: f64) -> bool {
    let mut inside = false;
    if let Some(edges) = ring.get(&(y.floor() as i32)) {
        for &(a, b, c, d) in edges {
            if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
                inside = !inside;
            }
        }
    }
    inside
}

fn grid(value: f64) -> i32 {
    (value / 5.0).floor() as i32
}

fn polygons(boundaries: &[Value]) -> (Vec<Polygon>, HashMap<(i32, i32), Vec<usize>>) {
    let mut polygons = Vec::new();
    let mut cells: HashMap<_, Vec<_>> = HashMap::new();
    for row in boundaries.iter().filter(|row| row["kind"] == "territory") {
        let code = row["country_code"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                format!(
                    "unmapped:{}",
                    row["source_country_code"].as_str().unwrap_or("unknown")
                )
            });
        let geometry = &row["geometry"];
        let coordinates = &geometry["coordinates"];
        let parts: Vec<&Value> = if geometry["type"] == "Polygon" {
            vec![coordinates]
        } else {
            coordinates.as_array().unwrap().iter().collect()
        };
        for part in parts {
            let mut bounds = [180.0_f64, 90.0_f64, -180.0_f64, -90.0_f64];
            for point in part[0].as_array().unwrap() {
                let x = point[0].as_f64().unwrap();
                let y = point[1].as_f64().unwrap();
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ];
            }
            let position = polygons.len();
            for x in grid(bounds[0])..=grid(bounds[2]) {
                for y in grid(bounds[1])..=grid(bounds[3]) {
                    cells.entry((x, y)).or_default().push(position);
                }
            }
            polygons.push(Polygon {
                code: code.clone(),
                bounds,
                rings: part.as_array().unwrap().iter().map(ring_index).collect(),
            });
        }
    }
    (polygons, cells)
}

fn location<'a>(
    polygons: &'a [Polygon],
    cells: &HashMap<(i32, i32), Vec<usize>>,
    x: f64,
    y: f64,
) -> BTreeSet<&'a str> {
    let mut codes = BTreeSet::new();
    if let Some(indices) = cells.get(&(grid(x), grid(y))) {
        for &index in indices {
            let p = &polygons[index];
            let [w, s, e, n] = p.bounds;
            if x >= w
                && x <= e
                && y >= s
                && y <= n
                && contains(&p.rings[0], x, y)
                && !p.rings[1..].iter().any(|ring| contains(ring, x, y))
            {
                codes.insert(p.code.as_str());
            }
        }
    }
    codes
}

fn source_coordinates(source: &Path, cities: &[City]) -> Result<HashMap<i64, bool>> {
    let expected: HashMap<_, _> = cities.iter().map(|city| (city.id, city)).collect();
    let mut archive = ZipArchive::new(File::open(source.join("cities500.zip"))?)?;
    let mut found = HashMap::new();
    for line in BufReader::new(archive.by_name("cities500.txt")?).lines() {
        let line = line?;
        let fields: Vec<_> = line.split('\t').collect();
        let Some(id) = fields.first().and_then(|id| id.parse::<i64>().ok()) else {
            continue;
        };
        if let Some(city) = expected.get(&id) {
            let latitude = fields.get(4).and_then(|v| v.parse::<f64>().ok());
            let longitude = fields.get(5).and_then(|v| v.parse::<f64>().ok());
            found.insert(
                id,
                latitude == Some(city.latitude) && longitude == Some(city.longitude),
            );
        }
    }
    Ok(found)
}

/// Assess the exact export inputs. The generated report is checksummed and
/// linked in the manifest alongside the data; it does not assert SQL tests
/// have run or establish independent validation of records.
pub(crate) fn build(
    tag: &str,
    snapshot: &str,
    source: &Path,
    cities: &[City],
    boundaries: &[Value],
    sources: &[Value],
) -> Result<Value> {
    let found = source_coordinates(source, cities)?;
    let (polygons, cells) = polygons(boundaries);
    if polygons.is_empty() {
        return Err(io::Error::other("No territory polygons for geographic audit").into());
    }
    let mut counts = BTreeMap::from([
        ("source_coordinates_match", 0usize),
        ("source_coordinates_differ", 0),
        ("source_record_missing", 0),
        ("geometry_match", 0),
        ("geometry_country_mismatch", 0),
        ("outside_generalized_land", 0),
    ]);
    let mut exceptions = Vec::new();
    for city in cities {
        let source_status = match found.get(&city.id) {
            Some(true) => "source_coordinates_match",
            Some(false) => "source_coordinates_differ",
            None => "source_record_missing",
        };
        let codes = location(&polygons, &cells, city.longitude, city.latitude);
        let geometry_status = if codes.contains(city.country_code.as_str()) {
            "geometry_match"
        } else if codes.is_empty() {
            "outside_generalized_land"
        } else {
            "geometry_country_mismatch"
        };
        *counts.get_mut(source_status).unwrap() += 1;
        *counts.get_mut(geometry_status).unwrap() += 1;
        if source_status != "source_coordinates_match" || geometry_status != "geometry_match" {
            exceptions.push(json!({
                "city_id": city.id, "country_code": city.country_code,
                "source_status": source_status, "geometry_status": geometry_status,
                "polygon_codes": codes
            }));
        }
    }
    exceptions.sort_by_key(|row| row["city_id"].as_i64());
    let scores: Vec<_> = sources
        .iter()
        .filter_map(|source| {
            Some((
                source["assessment"]["quality"]["score"].as_u64()?,
                source["assessment"]["non_contestability"]["score"].as_u64()?,
            ))
        })
        .collect();
    let quality = scores.iter().map(|(q, _)| *q);
    let non_contestability = scores.iter().map(|(_, n)| *n);
    Ok(json!({
        "schema_version": 1, "tag": tag, "snapshot": snapshot,
        "qualification": "not_institutionally_qualified",
        "scope": "Source-level evidence and geographic consistency, not independent factual certification.",
        "source_assessment": {
            "artifacts": sources.len(), "assessed": scores.len(),
            "quality": {"min": quality.clone().min(), "max": quality.max()},
            "non_contestability": {"min": non_contestability.clone().min(), "max": non_contestability.max()}
        },
        "sources": sources,
        "checks": {
            "city_geography": {
                "status": if exceptions.is_empty() {"no_consistency_exceptions"} else {"review_required"},
                "method": "Exact GeoNames coordinate comparison and point-in-polygon on generalized country geometry under the catalogue publication view; matches do not constitute independent verification.",
                "geometry_source_version": crate::datasets::cartography::VERSION,
                "scale_denominator": crate::datasets::cartography::SCALE,
                "total": cities.len(), "counts": counts,
                "review_count": exceptions.len(), "exceptions": exceptions
            },
            "independent_record_corroboration": {"status": "not_completed"},
            "institutional_qualification": {"status": "not_completed"}
        },
        "limitations": [
            "Generalized territory geometry is not legal delimitation.",
            "Gazetteer population values are not necessarily current official census observations.",
            "Territory language associations do not establish city-level usage.",
            "Named marine areas are not maritime jurisdictions.",
            "Scores are scoped source assessments, not record-level accuracy percentages."
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polygon_holes_and_unmapped_territories() {
        let rows = vec![json!({"kind":"territory","country_code":"AA",
        "geometry":{"type":"Polygon","coordinates":[
            [[0,0],[10,0],[10,10],[0,10],[0,0]],
            [[2,2],[4,2],[4,4],[2,4],[2,2]]
        ]}})];
        let (p, cells) = polygons(&rows);
        assert!(location(&p, &cells, 1.0, 1.0).contains("AA"));
        assert!(location(&p, &cells, 3.0, 3.0).is_empty());
        assert!(location(&p, &cells, -1.0, 1.0).is_empty());
    }
}
