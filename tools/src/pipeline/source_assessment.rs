//! Reviewable source-level quality and scoped contestability assessments.
//! These are editorial policy scores, not proofs of truth or sovereignty.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    pub score: u8,
    pub reason: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dimension {
    pub score: Option<u8>,
    pub reason: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quality {
    pub authority: Criterion,
    pub methodology: Criterion,
    pub traceability: Criterion,
    pub reproducibility: Criterion,
    pub score: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contestability {
    pub technical: Dimension,
    pub scientific: Dimension,
    pub political: Dimension,
    pub geopolitical: Dimension,
    pub score: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assessment {
    pub rubric_version: u8,
    pub reviewed_on: String,
    pub publisher: String,
    pub authority_type: String,
    pub scope: String,
    pub limitations: String,
    pub evidence: Vec<String>,
    pub quality: Quality,
    pub non_contestability: Contestability,
}
impl Assessment {
    pub fn validate(&self) -> io::Result<()> {
        let valid_text = |s: &str| !s.trim().is_empty();
        let date = self.reviewed_on.as_bytes();
        let valid_date = date.len() == 10
            && date[4] == b'-'
            && date[7] == b'-'
            && date
                .iter()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
        if self.rubric_version != 1
            || !valid_date
            || [
                &self.publisher,
                &self.authority_type,
                &self.scope,
                &self.limitations,
            ]
            .iter()
            .any(|s| !valid_text(s))
            || self.evidence.is_empty()
            || self
                .evidence
                .iter()
                .any(|url| !url.starts_with("https://") || url.chars().any(char::is_whitespace))
        {
            return Err(io::Error::other("Invalid source assessment metadata"));
        }
        let quality = [
            &self.quality.authority,
            &self.quality.methodology,
            &self.quality.traceability,
            &self.quality.reproducibility,
        ];
        if quality
            .iter()
            .any(|c| c.score > 4 || !valid_text(&c.reason))
        {
            return Err(io::Error::other("Invalid quality assessment criterion"));
        }
        let sum: u16 = quality.iter().map(|c| u16::from(c.score)).sum();
        let derived = (sum * 100 + 8) / 16;
        if u16::from(self.quality.score) != derived {
            return Err(io::Error::other(
                "Source quality score does not match its criteria",
            ));
        }
        let c = &self.non_contestability;
        let dims = [&c.technical, &c.scientific, &c.political, &c.geopolitical];
        if dims
            .iter()
            .any(|d| d.score.is_some_and(|s| s > 4) || !valid_text(&d.reason))
        {
            return Err(io::Error::other("Invalid non-contestability dimension"));
        }
        if dims.iter().filter_map(|d| d.score).min().map(|n| n * 25) != Some(c.score) {
            return Err(io::Error::other(
                "Non-contestability must be the minimum applicable dimension",
            ));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::Assessment;
    #[test]
    fn source_registry_assessments_match_rubric() {
        let entries: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/upstream-sources.json")).unwrap();
        for entry in entries.as_array().unwrap() {
            let assessment: Assessment =
                serde_json::from_value(entry["assessment"].clone()).unwrap();
            assessment.validate().unwrap();
            let mut incorrect = assessment.clone();
            incorrect.quality.score = (incorrect.quality.score + 1) % 101;
            assert!(incorrect.validate().is_err());
        }
    }
}
