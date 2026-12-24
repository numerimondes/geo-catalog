# Source-Backed Geo Catalog

**Target:** v0.4.1 → v0.5.0  
**Status:** Proposed roadmap — not implemented or institutionally qualified.  
**Principle:** Reuse existing authoritative and openly licensed data before creating new data.

## 0. Product architecture and responsibilities

Geo Catalog is not merely the final bundle of exported data. It is a project
with two fundamental, independently useful deliverables and an optional
third integration layer.

### Curated datasets and sources

The first deliverable is the curated body of geographic, linguistic and other
reference datasets: their upstream sources, selection criteria, provenance,
licences, quality and non-contestability assessments, corroboration evidence
and documented limitations. This is a product in its own right. Consumers can
discover, evaluate and reuse the qualified sources independently of the Geo
Catalog exports. Source-level assessments and record-level evidence remain
distinct; neither a score nor a curated source constitutes a blanket guarantee
of accuracy.

### Normalized and distributed outputs

The second deliverable is the reproducible, versioned output of the curation
and normalization pipeline. It includes joinable JSON datasets, ready-to-import
SQLite, PostgreSQL and MySQL/MariaDB SQL exports, manifests, checksums and the
machine-readable quality report. Consumers can use these artifacts directly
without constructing their own acquisition, normalization and export pipeline.
The output must remain traceable to the curated inputs and their assessments.

### Optional consumer adapters

A third layer may provide native integration packages for Rust, JavaScript or
TypeScript, Go, PHP and other ecosystems as demand warrants. These adapters
may handle release discovery, downloads, integrity verification, compatibility,
installation, querying and version transitions through a stable consumer-facing
interface. They consume the versioned outputs and their quality metadata;
they do not replace the source curation pipeline or dictate the storage engine
of the consuming application.

The curated data and distributed outputs must remain useful without any
adapter. Adapters are optional convenience and interoperability products,
not a prerequisite for using Geo Catalog.

## 1. Why this upgrade is necessary

Geo Catalog v0.4.1 provides consistent identifiers, documented source assessments,
versioned exports and reproducible checks. Its GitHub release reports 25 assessed
source artifacts, source quality scores ranging from 50 to 88 out of 100, and
non-contestability scores ranging from 25 to 100.

Of the 237,907 city records in the published release, 5,058 require geographic
review. This is a consistency signal rather than a count of proven errors. Some
points may be inaccurate; other apparent discrepancies may be caused by
generalized boundaries, omitted islands, different place definitions or disputed
territorial representations.

The next release should improve the evidence behind the data, not merely increase
scores. Structural integrity, source authority, record-level corroboration and
fitness for a particular use are distinct.

## 2. Objective

Create an automated system that discovers, obtains, normalizes, reconciles and
validates existing geographic and linguistic reference data, while retaining
traceable evidence of each assertion.

The owner should not have to inspect thousands of records manually. Ambiguous
records should remain unresolved rather than be corrected through speculation.
The system should prefer a reproducible, qualified subset of data to an apparently
complete but unsubstantiated catalogue.

Geo Catalog must remain open, freely usable, and contributable. Commercial reuse
and redistribution must be possible for every exported field under its applicable
licence. Do not integrate incompatible material into the unrestricted core.

## 3. Sources to evaluate and integrate

| Source | Proposed role | Qualification and limitations |
| --- | --- | --- |
| [Who's On First](https://www.whosonfirst.org/download/) | Cross-reference existing place IDs; administrative hierarchy and alternative geometries. | Downloadable SQLite, GeoJSON and other formats. Explicit concordances and geometry provenance. Some source material is GeoNames itself and cannot count as independent corroboration. Review upstream licensing per record or source. |
| [geoBoundaries](https://www.geoboundaries.org/api) | More detailed administrative geometries and automated containment checks. | Versioned API, ADM0–ADM5 where available; check source date, licence and territorial viewpoint for each layer. Some layers have restrictive or share-alike terms. |
| [GHSL Urban Centre Database R2024A](https://data.europa.eu/data/datasets/1a338be6-7eaf-480c-9664-3a8ade88cbcd) | Independent scientific characterization of urban centres, population and geometry. | European Commission JRC; 11,422 harmonized urban centres. [CC BY 4.0](https://human-settlement.emergency.copernicus.eu/faq.php). Urban centres are not identical to municipalities or all settlements. |
| [NGA Geographic Names Server](https://geonames.nga.mil/geonames/GNSData/) | Additional geographic names, identifiers and approximate locations outside the United States. | Official U.S. standard foreign geographic names; not a definitive authority for sovereignty, exact coordinates or national census figures. U.S. names require USGS GNIS. |
| [UN SALB](https://www.un.org/geospatial/en/salb/data) | Reference for national administrative-boundary evidence. | Coverage varies; terms may limit commercial use or changes. Use for comparison only unless the particular data are cleared for redistribution. |
| [UN Demographic Yearbook](https://unstats.un.org/unsd/demographic/products/dyb/City_Page.htm) | Officially reported population of capitals and large cities. | Limited coverage and non-identical definitions/reference periods. Preserve statistical scope and date. |
| [Moroccan HCP RGPH 2024](https://www.hcp.ma/Population-legale-du-Royaume-du-Maroc-repartie-par-regions-provinces-et-prefectures-et-communes-selon-les-resultats-du_a3974.html) | Pilot national statistical source for regions, provinces, prefectures and communes. | Excel available; confirm reuse terms and official geographic identifiers. Do not confuse commune population with city or urban-centre population. |
| [Overture Maps divisions](https://docs.overturemaps.org/guides/divisions/) | Candidate independent comparison where provenance permits. | Combines OpenStreetMap and geoBoundaries; ODbL share-alike obligations require explicit licensing assessment and separation where appropriate. |

Source qualification must also cover all existing upstream sources (languages,
currencies, domains, calling codes, grammar, and cartography). New oceanographic
and other scientific domains should undergo the same process when introduced.
No source is universally authoritative; authority is assessed for a stated claim.

Useful source documentation:

- [Who's On First concordances](https://whosonfirst.org/docs/concordances/)
- [Who's On First data licensing](https://whosonfirst.org/docs/licenses/)
- [geoBoundaries product terms](https://www.geoboundaries.org/countryDownloads)
- [GHSL methodology](https://data.europa.eu/doi/10.2760/3046391)
- [UN SALB programme](https://www.un.org/geospatial/en/salb)
- [NGA Foreign Geographic Names procedures](https://geonames.nga.mil/geonames/GNSSearch/GNSDocs/pdfdocs/fnc/FNC_PPP_Latest.pdf)

## 4. Automated pipeline

### Phase A — Source discovery and acquisition

- [ ] Extend the upstream registry with typed source identifiers, publishers,
  jurisdiction, claim scope, licence, attribution, version, retrieval URLs,
  refresh policy, methodology and known upstream dependencies.
- [ ] Build adapters for the existing programmatic download mechanisms. Prefer
  versioned bulk files, metadata APIs and release archives over page scraping.
- [ ] Record URLs, retrieval timestamps, release/version IDs, checksums, sizes
  and source licences; keep raw inputs separate from normalized data.
- [ ] Detect schema changes, failed retrievals, stale datasets and incompatible
  licensing. Never silently substitute an unqualified source.
- [ ] Automate the discovery of candidate source updates; admit only sources
  whose identity, redistribution rights and scope are established.

### Phase B — Normalize without losing evidence

- [ ] Normalize place identifiers, names and variants, country/administrative
  codes, geometry, coordinate reference systems and dates.
- [ ] Preserve the original upstream values, feature types and geometries.
- [ ] Distinguish settlement, municipality, urban centre, population observation,
  geographic area, political jurisdiction, and legal boundary.
- [ ] Preserve the country/territory source representation independently of
  Geo Catalog's explicitly documented publication view.
- [ ] Keep uncertainty, feature precision, source attribution and territorial
  viewpoints machine-readable.

### Phase C — Entity resolution

- [ ] Import Who's On First administrative SQLite distributions or another
  versioned format with the concordance table.
- [ ] Join existing GeoNames identifiers to Who's On First by explicit
  concordance (gn:id), with cardinality and conflict checks.
- [ ] Extend linkage to other verified external identifiers and administrative
  codes, including official national statistical identifiers when available.
- [ ] For unmatched records, use deterministic candidate generation combining
  names and aliases, feature type, hierarchy, language/script and location.
- [ ] Record ambiguous matches rather than choosing the closest point blindly.
- [ ] Preserve stable Geo Catalog IDs and maintain external-ID relationships.
- [ ] Identify shared upstream dependencies. Never count a copied GeoNames
  observation as independent evidence from a second provider.

### Phase D — Geographic corroboration

- [ ] Compare city coordinates to qualified independent geometry and place
  references; use detailed geoBoundaries or other licensed authoritative
  geometry in addition to the current generalized Natural Earth base.
- [ ] Compare geometry at stated precision and with correct CRS, antimeridian,
  coastline, island and polygon-hole handling.
- [ ] Distinguish confirmed offshore contradictions, coast/generalization
  limits, incorrect feature matching, administrative-level differences and
  disputed territory representations.
- [ ] Reassess the 5,058 v0.4.1 review records automatically first, then run
  the same checks across the entire catalogue.
- [ ] Add regression cases for Sintra, Sines/Sines Municipality, Tanger,
  Fnideq, Ceuta/Sebta, Benzú, small islands and coastal locations.
- [ ] Retain every unresolved discrepancy with its source and explanation.
  Never shift a coordinate simply to make a point fall within land.

### Phase E — Statistical and other domain corroboration

- [ ] Add GHSL urban-centre records as distinct entities with explicit
  population definitions, coverage, reference years and uncertainty.
- [ ] Cross-reference appropriate statistical observations from the UN and
  national statistical offices; start with the HCP pilot, then scale via adapters.
- [ ] Never replace a city population with a municipality, agglomeration or
  modelled estimate unless equivalence is established.
- [ ] Verify linguistic associations, currency periods, calling codes and
  domain names against the competent sources for each assertion.
- [ ] Treat administrative and geopolitical claims separately from technical
  observations; no score can settle a legal or sovereign dispute.

### Phase F — Evidence and decision policy

- [ ] Define auditable record-level evidence, potentially as separate datasets
  rather than repeating entire source metadata on every row.
- [ ] Support statuses such as source-reported, independently corroborated,
  inconsistent, ambiguous, unavailable and superseded.
- [ ] Store source IDs, release IDs, source record IDs, provenance lineage,
  geometry or observation scope, validation method, timestamp and reason.
- [ ] Design a deterministic correction/override policy before changing any
  source-reported value. Only apply a correction automatically when the entity
  and claim are unambiguous and qualified evidence supports it.
- [ ] Preserve conflicting observations and explain the chosen value. Do not
  falsely classify a remaining source-reported record as verified.
- [ ] Keep the source assessment rubric; add record-level metrics separately.
  Do not adjust source scores merely to improve the displayed result.

### Phase G — Release, reporting and consumer experience

- [ ] Integrate the pipeline into the Rust exporter and GitHub Actions; no
  manual record-by-record maintenance required.
- [ ] Extend quality.json to report coverage, independent corroboration,
  unresolved findings, source availability, licence exclusions and statistics
  per dataset, claim type and territory; bind it to the release manifest.
- [ ] Generate a change report comparing v0.5.0 with v0.4.1 using comparable
  denominators, methods and pinned source snapshots.
- [ ] Add fixture-based tests for match decisions, licensing gates,
  ambiguous and contradictory sources, and known geographic regressions.
- [ ] Verify all exported JSON, checksums and the complete SQLite, PostgreSQL
  and MariaDB imports.
- [ ] Update Production readiness, Source assessment, CLI reference and
  Overview's generated callout. Explain the distinction between published
  data, corroborated data, and institutionally qualified use.
- [ ] Make the map show review status and provenance; allow consumers to
  filter unresolved coordinates without deleting them from the source record.
- [ ] Provide deterministic qualified-data selection for applications such
  as The Best Recruit, with no silent fallback to unqualified facts.

## 5. Acceptance criteria for v0.5.0

- The three prioritized source families are tested against real, versioned
  data and integrated only where the relevant licences and scope permit.
- Existing published city IDs remain resolvable, with explicit crosswalks
  and independently corroborated versus source-reported states.
- All city records receive a reproducible automated check; results from the
  baseline 5,058 review records are accounted for without unexplained removal.
- No source counts as independent corroboration merely because it republishes
  another source.
- No arbitrary geographic corrections, fabricated population values or
  artificial score increases.
- Each accepted assertion is traceable to evidence; each excluded or unresolved
  assertion carries a reason that applications can inspect.
- The release quality report provides measurable improvement and accurately
  communicates remaining uncertainty. Compare equivalent scopes rather than
  requiring an arbitrary universal score or zero exceptions.
- Release builds, data integrity, SQL imports and documentation/visualization
  tests all pass before tagging and publication.
- The catalogue is not marketed as an institutional source of truth until the
  claim-specific qualification requirements are actually met.

## 6. Execution order

1. Capture exact v0.4.1 baseline and establish source adapters.
2. Run a proof of concept for explicit Who's On First concordances against
   existing city IDs and measure independent geometry coverage.
3. Evaluate detailed geoBoundaries geometry and automate review exceptions.
4. Integrate GHSL and the relevant official population observations as
   separate, traceable, correctly scoped data.
5. Automate the entire pipeline, then expand coverage from the evidence
   gathered rather than adding sources indiscriminately.
6. Run release acceptance tests and publish a qualified v0.5.0 candidate.

The work must remain automated, repeatable and auditable. Human intervention is
reserved for genuine unresolved evidence, policy or licensing decisions, not
routine record matching or generation.
