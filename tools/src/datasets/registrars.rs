//! Extract registrar identifiers and registry status from the public IANA protocol
//! registry. An IANA registrar ID does not describe permission for any TLD.

use crate::datasets::geography::Result;
use serde::Serialize;
use std::{collections::BTreeMap, io, path::Path};

pub const FILE: &str = "iana-registrar-ids.csv";
pub const SOURCE: &str = "https://www.iana.org/assignments/registrar-ids/registrar-ids-1.csv";
pub const TERMS: &str = "https://www.iana.org/help/licensing-terms";

pub use super::domains::required;

#[derive(Serialize)]
pub struct Registrar {
    pub iana_id: u32,
    pub name: String,
    pub source_status: String,
}

/// Preserve assigned identifiers and their upstream status, excluding reserved
/// records and RDAP endpoints. Reject malformed or ambiguous snapshots.
pub fn read(path: &Path) -> Result<Vec<Registrar>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader
        .headers()?
        .iter()
        .ne(["ID", "Registrar Name", "Status", "RDAP Base URL"])
    {
        return Err(io::Error::other("Unexpected IANA registrar CSV header").into());
    }
    let mut assigned = BTreeMap::new();
    let mut ids = std::collections::BTreeSet::new();
    for result in reader.records() {
        let row = result?;
        let iana_id = row[0].parse::<u32>()?;
        if iana_id == 0 || !ids.insert(iana_id) {
            return Err(io::Error::other(format!(
                "Invalid or duplicate IANA registrar ID {iana_id}"
            ))
            .into());
        }
        let source_status = &row[2];
        match source_status {
            "Reserved" => continue,
            "Accredited" | "Terminated" => {}
            _ => {
                return Err(io::Error::other(format!(
                    "Unknown IANA registrar status at ID {iana_id}"
                ))
                .into());
            }
        }
        let name = &row[1];
        if name.trim().is_empty()
            || name.chars().count() > 255
            || name.chars().any(char::is_control)
        {
            return Err(io::Error::other(format!(
                "Invalid IANA registrar organization name at ID {iana_id}"
            ))
            .into());
        }
        assigned.insert(
            iana_id,
            Registrar {
                iana_id,
                name: name.to_owned(),
                source_status: source_status.to_owned(),
            },
        );
    }
    if assigned.is_empty() {
        return Err(io::Error::other("No assigned IANA registrars found").into());
    }
    Ok(assigned.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::read;
    use std::path::PathBuf;

    #[test]
    #[ignore = "requires GEO_TEST_IANA_REGISTRARS pointing to the official IANA CSV"]
    fn official_registry_preserves_status_and_omits_reserved_ids() {
        let path = PathBuf::from(
            std::env::var_os("GEO_TEST_IANA_REGISTRARS")
                .expect("set GEO_TEST_IANA_REGISTRARS to the official IANA CSV"),
        );
        let rows = read(&path).expect("official registrar CSV should be valid");
        assert!(rows.iter().all(|row| row.iana_id != 1));
        assert!(rows.iter().any(|row| row.iana_id == 2
            && row.name == "Network Solutions, LLC"
            && row.source_status == "Accredited"));
        assert!(rows.iter().any(|row| row.source_status == "Terminated"));
        assert!(rows.windows(2).all(|w| w[0].iana_id < w[1].iana_id));
    }
}
