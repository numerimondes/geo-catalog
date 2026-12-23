# Source assessment

A source can be authoritative for some information and unsuitable for other claims. Geo Catalog records a structured assessment for each upstream data source. The evaluation is a versioned, reviewable catalogue policy, not a certificate of truth.

## Assessment structure

The [upstream registry](https://github.com/numerimondes/geo-catalog/blob/main/data/upstream-sources.json) has an `assessment` object for every source, with a [JSON schema](https://github.com/numerimondes/geo-catalog/blob/main/data/upstream-sources.schema.json).

| Field | Meaning |
| --- | --- |
| `rubric_version` | Version of the scoring method. |
| `reviewed_on` | Assessment review date. |
| `publisher`, `authority_type` | Publisher and role for the scoped claim. |
| `scope`, `limitations` | What the evidence supports and what it cannot establish. |
| `evidence` | Links to primary documentation supporting the assessment. |
| `quality` | Four scored criteria, their reasons and derived percentage. |
| `non_contestability` | Four separate dimensions, their reasons and conservative aggregate. |

The export manifest preserves this assessment together with the exact source URL, artifact hash and byte length. These are distinct from the source licence, version and integrity checks.

## Quality score

The criteria are authority, methodology, traceability and reproducibility. Each is scored from 0 to 4:

| Score | Interpretation |
| --- | --- |
| 0 | Unknown or no adequate evidence. |
| 1 | Limited, informal or incomplete evidence. |
| 2 | Documented aggregation or secondary evidence. |
| 3 | Recognized specialist source, documented method or versioned evidence. |
| 4 | Competent authority, directly traceable operational records or pinned verified artefacts, as applicable. |

Let $a$, $m$, $t$ and $r$ denote the four quality criteria. The score is:

$$
Q = \operatorname{round}\left(100 \cdot \frac{a+m+t+r}{16}\right)
$$

## Non-contestability score

Each applicable dimension is scored independently, with a reason.

| Dimension | Question |
| --- | --- |
| Technical | Is the identifier, standard or operational record directly verifiable? |
| Scientific | Does the evidence support the observation, with a documented method and uncertainty? |
| Political | Does the claim depend on political policy, legal classification or disputed terminology? |
| Geopolitical | Does it depend on recognition, sovereignty, jurisdiction or disputed boundaries? |

| Score | Interpretation |
| --- | --- |
| 0 | Insufficient evidence for the claim. |
| 1 | Material contention, differing policies, uncertain definitions, or estimates. |
| 2 | Documented but generalized or scientifically revisable evidence. |
| 3 | Strong evidence within a defined scope, with recognized limitations. |
| 4 | Authoritative, verifiable record within the stated scope. |
| null | Dimension does not apply to the stated claim. |

Let $D$ be the set of applicable dimension scores. The aggregate is:

$$
N=25\min_{d\in D}d
$$

The minimum prevents strong technical evidence from masking scientific or geopolitical contention. A value of 100 applies only to the scoped assertion and is not a guarantee about every record.

## Examples and review

IANA is authoritative for the DNS root delegations it records, not for sovereignty. GeoNames aggregates geographic records and permits corrections, so population observations are not automatically census figures. Natural Earth provides generalized geometry and de facto boundary representations; it is not a legal adjudicator. Glottolog is a scholarly catalogue, not proof of language use or official status in any specific city.

For changes, link primary evidence, document the assessment's scope and explain each revised score. Source-level assessments cannot be copied to every record as a confidence claim. Keep specific disputed observations, source provenance and future publication overrides explicit and reproducible.


See the [production readiness and known issues register](../00-getting-started/03-production-readiness.en.md) for unresolved data-quality findings and release qualification.
