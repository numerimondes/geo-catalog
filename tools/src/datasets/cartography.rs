//! Versioned Natural Earth cartographic geometry, not legal delimitation.
//! Preserve upstream coordinates and source identifiers; public territory links
//! use the same publication projection as the geographic catalogue.
use crate::datasets::geography::{Country, GROUPED_DESTINATION, GROUPED_SOURCE, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io, path::Path};

pub const VERSION: &str = "5.1.1";
pub const SCALE: u64 = 110_000_000;
pub const BASE: &str =
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.1/geojson/";
pub const LICENSE: &str = "https://www.naturalearthdata.com/about/terms-of-use/";
pub const SOURCES: [(&str, &str, &str); 4] = [
    (
        "ne_110m_coastline.geojson",
        "851f581ff5ffb844deed8ae1a9ce22e3c4bb3d74fa342cadb5d8e39b41ae7c3c",
        "coastline",
    ),
    (
        "ne_110m_admin_0_boundary_lines_land.geojson",
        "d42479fd79552cca4eec7f85fcdca717a790d29ff06be7676f1af0568c6d3f7c",
        "boundary",
    ),
    (
        "ne_110m_admin_0_countries.geojson",
        "6866c877d39cba9c357620878839b336d569f8c662d3cfab4cb1dbe2d39c977f",
        "territory",
    ),
    (
        "ne_110m_geography_marine_polys.geojson",
        "b9c3f7f557d0ff5217906adc82b66ecdac14aa7438df7e518cf6675d037bceb8",
        "marine",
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
        && row["scale_denominator"] == SCALE
        && row["source"].as_str().is_some_and(|s| s.starts_with(BASE))
        && valid_geometry(&row["geometry"])
        && if marine {
            matches!(kind, "ocean" | "sea" | "bay" | "gulf")
                && matches!(shape, "Polygon" | "MultiPolygon")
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

pub struct Cartography {
    pub boundaries: Vec<Value>,
    pub marine: Vec<Value>,
}
pub fn read(source: &Path, countries: &[Country]) -> Result<Cartography> {
    let codes: BTreeSet<_> = countries.iter().map(|r| r.code.as_str()).collect();
    let mut result = Cartography {
        boundaries: Vec::new(),
        marine: Vec::new(),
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
            if kind == "marine" {
                let name = props["name"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Marine feature missing name"))?;
                let row = json!({"id":id,"kind":classification,"name":name,"source_feature_id":source_id,"source_version":VERSION,"scale_denominator":SCALE,"source":url,"geometry":geometry});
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
