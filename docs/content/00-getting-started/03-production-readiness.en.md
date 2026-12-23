# Production readiness

## Can this release be used in production or as an institutional source of truth?

Not as an unconditional source of truth. Geo Catalog is a versioned reference catalogue assembled from independent upstream datasets. It can support applications that accept its documented scope and limitations, but it is not an independently certified geographic, statistical or legal authority.

For production, qualify each dataset and each intended use separately. Pin the release, verify its hashes, examine the source evidence, and corroborate consequential records against the competent authority. Do not use the catalogue alone for legal boundaries, sovereign recognition, population statistics, emergency services, navigation or other decisions requiring authoritative accuracy.

<!-- release-readiness -->

## Known issues and limitations

The following register records observed problems and unresolved limitations. An open issue is not automatically an error in every affected record. A successful import, schema validation or checksum is not evidence that a fact is correct.

| Status | Area | Issue and required action |
| --- | --- | --- |
| Open | City coordinates | Some upstream coordinates disagree with land or territory geometry. Verify the named place and its geographic feature type with the competent mapping authority. Never silently move a point. |
| Open | Coastlines and islands | Generalized boundaries can place valid coastal locations outside land or omit small islands. Use appropriately detailed, independently sourced geometry; publish the intended scale. |
| Open | Territory attribution | Country-code disagreement can reflect upstream errors, administrative differences, disputed borders or cartographic conventions. Retain the source attribution and publication policy separately. |
| Open | Population | Gazetteer populations may be estimates, historical, municipal or urban totals with inconsistent reference dates. Use national statistical offices or census records for institutional claims. |
| Open | Language associations | A territory association does not establish official status, speaker prevalence or use in a particular city. Check official legal texts and appropriately scoped linguistic evidence. |
| Open | Marine areas | Named seas and oceans are not maritime jurisdictions; geographic coverage and geometry may be incomplete. Legal limits, maritime jurisdiction and bathymetry require separately qualified sources. |
| Open | Source scores | A strong source for one claim is not necessarily authoritative for another. Source assessments are documented editorial evaluations, not record-level probabilities or certifications. |

## Recorded geographic audit

On 23 December 2026, a reproducible audit was run on the local **v0.2.2** dataset snapshot. It compared every exported city coordinate to the retrieved GeoNames cities500 archive and tested containment against pinned Natural Earth v5.1.1 country geometry at 1:10,000,000.

| Check | Records |
| --- | ---: |
| Exported city records | 237,873 |
| Exact coordinate matches with the retrieved source | 237,873 |
| Missing or differing source coordinates | 0 |
| Point located within the declared territory geometry | 232,816 |
| Point located within a different territory geometry | 1,341 |
| Point outside generalized land geometry | 3,716 |
| Total records requiring geographic review | 5,057 |

These figures are specific to the audited files, not an assessment of every release. The audit uses the catalogue's territory publication view, including its mapping of Natural Earth's EH code to MA; it does not adjudicate sovereignty. A geometry match is only a consistency check, not proof of location accuracy. A mismatch is a review signal, not necessarily a proven error.

The GeoNames record for Sintra (ID 2262912) is an example requiring review: the source's latitude places it offshore, and GeoNames' [own quality-control report](https://qa.geonames.org/qa/2026-12-21/chkLocationCities.html) flags the record. The [municipal map](https://cm-sintra.pt/images/01-CMS2018/municipal/institucional/sobre_o_concelho/MapaFace1-2019-DTUR-PtGb.pdf) identifies a different location for the town hall. That location should not be substituted automatically for an unspecified city reference point.

### Reproduce the audit

Use the original pinned inputs and run the repository's geographic audit:

```bash
node scripts/audit-geography.mjs \
  --data-dir dist \
  --source-dir tmp/sources \
  --out tmp/geographic-audit
```

The audit writes a summary by territory and a machine-readable list of coordinate exceptions. The audited files were identified by the following SHA-256 digests:

| Input | SHA-256 |
| --- | --- |
| cities.json | `da33cb78156bb9c3a392ed2977f8eb5de2f9f7d6d60d652ebb66acdd93075336` |
| cities500.zip | `455541efa7c0eeb829a28f44a4068288f1e4aa67786aaf1091ca798a1f4efd10` |
| ne_10m_admin_0_countries.geojson | `239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255` |

## Machine-readable quality report

New cartographic exports generate `quality.json`, listed in the manifest and SHA256SUMS. It contains the release tag, source assessments, source and geometry consistency counts, city identifiers requiring review, and explicitly outstanding qualification checks. This is a data-only reference artifact, not a SQL table or institutional certificate. Older releases may not include it.

## Source hygiene and release qualification

Prefer primary sources for the specific claim: competent national mapping agencies for locations and administrative geography, national statistical offices for population, and competent legal or hydrographic authorities where jurisdiction is relevant. International aggregators may aid discovery but do not replace these authorities.

Before claiming institutional suitability, document the source's authority, date, scope, licensing, uncertainty, independent corroboration and unresolved discrepancies. Record the affected identifiers, evidence, severity and resolution of each finding; keep unresolved issues visible across releases. Corrections require traceable evidence and a documented override policy.

See [Source assessment](../15-maintenance/01-source-assessment.en.md) for the scoring method and [Upstream data sources](../10-references/03-sources.en.md) for provenance. A release-specific source score measures the evidence recorded in its manifest; it is not a percentage of verified records.
