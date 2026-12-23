//! Versioned Natural Earth cartographic geometry, not legal delimitation.
//! Preserve upstream coordinates and source identifiers; public territory links
//! use the same publication projection as the geographic catalogue.
use crate::datasets::geography::{Country, GROUPED_DESTINATION, GROUPED_SOURCE, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io, path::Path};

pub const VERSION: &str = "5.1.1";
pub const SCALE: u64 = 10_000_000;
pub const MARINE_SCALE: u64 = 50_000_000;
pub const BASE: &str =
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.1/geojson/";
pub const LICENSE: &str = "https://www.naturalearthdata.com/about/terms-of-use/";
pub const SOURCES: [(&str, &str, &str); 5] = [
    (
        "ne_10m_coastline.geojson",
        "6f75ae0e0de157b14946e2255eb1f5486d9a13819032e26d4610852d296788f6",
        "coastline",
    ),
    (
        "ne_10m_admin_0_boundary_lines_land.geojson",
        "74d9c16229c095fde65943a9919e337682f044bcebccb120764f38edf3b70f4a",
        "boundary",
    ),
    (
        "ne_10m_admin_0_countries.geojson",
        "239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255",
        "territory",
    ),
    (
        "ne_50m_geography_marine_polys.geojson",
        "6fe58083e0cc5c7fad9e396970e28a8580bbd8770cfa4d1d7b5a34423e912f97",
        "marine",
    ),
    (
        "ne_10m_geography_regions_polys.geojson",
        "b7b26e50ea917d3696aec87f932def2bf5f890f5770e441d59c162c6f4c92a77",
        "island",
    ),
];

pub fn required(tag: &str) -> bool {
    let parts: Vec<_> = tag
        .trim_start_matches('v')
        .split('.')
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    matches!(parts.as_slice(), [a,b,c] if (*a,*b,*c)>=(0,4,1))
}

fn position(value: &Value) -> bool {
    value.as_array().is_some_and(|p| {
        p.len() == 2
            && p[0].as_f64().is_some_and(|x| (-180.0..=180.0).contains(&x))
            && p[1].as_f64().is_some_and(|y| (-90.0..=90.0).contains(&y))
    })
}
fn line(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|p| p.len() >= 2 && p.iter().all(position))
}
fn ring(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|p| p.len() >= 4 && p.first() == p.last() && p.iter().all(position))
}
fn polygon(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|p| !p.is_empty() && p.iter().all(ring))
}
pub fn valid_geometry(geometry: &Value) -> bool {
    let coords = &geometry["coordinates"];
    match geometry["type"].as_str() {
        Some("LineString") => line(coords),
        Some("MultiLineString") => coords
            .as_array()
            .is_some_and(|p| !p.is_empty() && p.iter().all(line)),
        Some("Polygon") => polygon(coords),
        Some("MultiPolygon") => coords
            .as_array()
            .is_some_and(|p| !p.is_empty() && p.iter().all(polygon)),
        _ => false,
    }
}
pub fn valid_row(row: &Value, marine: bool) -> bool {
    let kind = row["kind"].as_str().unwrap_or_default();
    let shape = row["geometry"]["type"].as_str().unwrap_or_default();
    row["source_version"] == VERSION
        && row["scale_denominator"] == if marine { MARINE_SCALE } else { SCALE }
        && row["source"].as_str().is_some_and(|s| s.starts_with(BASE))
        && valid_geometry(&row["geometry"])
        && if marine {
            matches!(
                kind,
                "ocean"
                    | "sea"
                    | "bay"
                    | "gulf"
                    | "strait"
                    | "channel"
                    | "reef"
                    | "sound"
                    | "river"
            ) && matches!(shape, "Polygon" | "MultiPolygon")
                && row["name"].as_str().is_some_and(|s| !s.is_empty())
        } else if kind == "territory" {
            matches!(shape, "Polygon" | "MultiPolygon")
        } else {
            matches!(kind, "coastline" | "boundary" | "disputed_boundary")
                && matches!(shape, "LineString" | "MultiLineString")
                && row["country_code"].is_null()
                && row["source_country_code"].is_null()
        }
}

pub fn valid_island_row(row: &Value) -> bool {
    matches!(row["kind"].as_str(), Some("island" | "island_group"))
        && row["source_version"] == VERSION
        && row["scale_denominator"] == SCALE
        && row["source"].as_str().is_some_and(|s| s.starts_with(BASE))
        && row["name"].as_str().is_some_and(|s| !s.is_empty())
        && matches!(
            row["geometry"]["type"].as_str(),
            Some("Polygon" | "MultiPolygon")
        )
        && valid_geometry(&row["geometry"])
}

pub struct Cartography {
    pub boundaries: Vec<Value>,
    pub marine: Vec<Value>,
    pub islands: Vec<Value>,
}
pub fn read(source: &Path, countries: &[Country]) -> Result<Cartography> {
    let codes: BTreeSet<_> = countries.iter().map(|r| r.code.as_str()).collect();
    let mut result = Cartography {
        boundaries: Vec::new(),
        marine: Vec::new(),
        islands: Vec::new(),
    };
    for (file, expected, kind) in SOURCES {
        let bytes = fs::read(source.join(file))?;
        if format!("{:x}", Sha256::digest(&bytes)) != expected {
            return Err(
                io::Error::other(format!("Natural Earth pinned digest mismatch: {file}")).into(),
            );
        }
        let data: Value = serde_json::from_slice(&bytes)?;
        let features = data["features"]
            .as_array()
            .ok_or_else(|| io::Error::other("Expected GeoJSON feature collection"))?;
        for feature in features {
            let props = &feature["properties"];
            let geometry = &feature["geometry"];
            let classification = props["FEATURECLA"]
                .as_str()
                .or_else(|| props["featurecla"].as_str())
                .unwrap_or(kind);
            if kind == "island" && !matches!(classification, "Island" | "Island group") {
                continue;
            }
            let source_id = props["NE_ID"].as_u64().or_else(|| props["ne_id"].as_u64());
            // Natural Earth can reuse a feature ID across segments. The geometry
            // digest disambiguates those segments without relying on row order.
            let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(geometry)?));
            let id = format!(
                "ne:{}:{}:{}",
                kind,
                source_id.map_or_else(|| "geometry".to_owned(), |id| id.to_string()),
                digest
            );
            let url = format!("{BASE}{file}");
            if kind == "island" {
                let name = props["NAME_EN"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| props["NAME"].as_str())
                    .ok_or_else(|| io::Error::other("Island missing name"))?;
                let kind = if classification == "Island" {
                    "island"
                } else {
                    "island_group"
                };
                let row = json!({"id":id,"kind":kind,"name":name,"source_feature_id":source_id,"source_version":VERSION,"scale_denominator":SCALE,"source":url,"geometry":geometry});
                if !valid_island_row(&row) {
                    return Err(io::Error::other(format!("Invalid island: {id}")).into());
                }
                result.islands.push(row);
            } else if kind == "marine" {
                let name = props["name_en"]
                    .as_str()
                    .filter(|name| !name.trim().is_empty())
                    .or_else(|| props["name"].as_str())
                    .ok_or_else(|| io::Error::other("Marine feature missing name"))?;
                let row = json!({"id":id,"kind":classification,"name":name,"source_feature_id":source_id,"source_version":VERSION,"scale_denominator":MARINE_SCALE,"source":url,"geometry":geometry});
                if !valid_row(&row, true) {
                    return Err(io::Error::other(format!("Invalid marine feature: {id}")).into());
                }
                result.marine.push(row);
            } else {
                let source_code = if kind == "territory" {
                    props["ISO_A2_EH"]
                        .as_str()
                        .filter(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_uppercase()))
                } else {
                    None
                };
                let country_code = source_code
                    .map(|code| {
                        if code == GROUPED_SOURCE {
                            GROUPED_DESTINATION
                        } else {
                            code
                        }
                    })
                    .filter(|code| codes.contains(code));
                let kind = if kind == "boundary"
                    && ["disput", "indefinite", "line of control"]
                        .iter()
                        .any(|p| classification.to_lowercase().contains(p))
                {
                    "disputed_boundary"
                } else {
                    kind
                };
                let row = json!({"id":id,"kind":kind,"classification":classification,"source_feature_id":source_id,"source_country_code":source_code,"country_code":country_code,"source_version":VERSION,"scale_denominator":SCALE,"source":url,"geometry":geometry});
                if !valid_row(&row, false) {
                    return Err(
                        io::Error::other(format!("Invalid cartographic feature: {id}")).into(),
                    );
                }
                result.boundaries.push(row);
            }
        }
    }
    result
        .boundaries
        .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    result
        .marine
        .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let boundary_ids: BTreeSet<_> = result
        .boundaries
        .iter()
        .filter_map(|r| r["id"].as_str())
        .collect();
    let marine_ids: BTreeSet<_> = result
        .marine
        .iter()
        .filter_map(|r| r["id"].as_str())
        .collect();
    if boundary_ids.len() != result.boundaries.len() || marine_ids.len() != result.marine.len() {
        return Err(io::Error::other("Duplicate cartographic feature identifier").into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_and_version_contract() {
        assert!(!required("v0.4.0"));
        assert!(required("v0.4.1"));
        assert!(required("v1.0.0"));
        assert!(valid_geometry(
            &json!({"type":"LineString","coordinates":[[0,0],[2,3]]})
        ));
        assert!(!valid_geometry(
            &json!({"type":"LineString","coordinates":[[181,0],[2,3]]})
        ));
        assert!(valid_geometry(
            &json!({"type":"Polygon","coordinates":[[[0,0],[2,0],[2,3],[0,0]]]})
        ));
        assert!(!valid_geometry(
            &json!({"type":"Polygon","coordinates":[[[0,0],[2,0],[2,3],[1,0]]]})
        ));
    }
}
