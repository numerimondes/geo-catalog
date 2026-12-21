# Domain extensions and registrars roadmap

**Roadmap; extensions begin in v0.2.1.** This adds linked reference datasets, not fields to a
country row. Keep them optional in the release manifest for existing consumers.
No registration, purchase, reseller shop, pricing, domain availability,
individual registrant/contact data, or WHOIS/RDAP harvesting is planned here.

## Scope and sources

| Dataset | Scope | Primary source |
| --- | --- | --- |
| `domain_extensions` | Root-zone extension, IANA category and delegation status, registry manager, explicit country or territory link where sourced | [IANA Top-Level Domain Registry](https://www.iana.org/domains/root/db) |
| `domain_registrars` | Organisation name, stable identifier, separate accreditation status where available; omit personal contacts | [IANA Registrar IDs](https://www.iana.org/assignments/registrar-ids) for IDs and recorded statuses; [ICANN's current list](https://www.icann.org/en/contracted-parties/accredited-registrars/list-of-accredited-registrars) for active ICANN accreditation |
| `domain_registrar_authorizations` | Verified relationship between a registrar or local provider and an extension; record the source and scope | The extension's own registry or designated authority; pilot with [ANRT's .ma provider directory](https://www.registre.ma/prestataire) |

Use lowercase DNS ASCII labels (IDNA A-label) as extension keys and keep any
Unicode display label separately. Keep IANA registrar IDs nullable for local
providers without one; use namespaced source identifiers for those records.
Do not merge entries solely by name. A registry manager, a registrar and a
reseller are distinct roles. Save source URL, source status and verification
date per relationship. Record coverage and unknowns; absence of public
evidence is not a finding that a provider is unauthorized.

[IANA lists .ma as a country-code extension managed by ANRT](https://www.iana.org/domains/root/db/ma.html)
and [.com as a generic extension managed by VeriSign Global Registry Services](https://www.iana.org/domains/root/db/com.html).
Join .ma to Morocco; leave .com's country link null. The registry manager's
business address, a registrar's domicile or an extension's marketing do not
establish a country link. ICANN accreditation alone does not establish
authorization for a particular extension: the [ICANN guidance](https://www.icann.org/en/contracted-parties/accredited-registrars/resources/agreements-and-policies)
identifies a separate agreement with each relevant gTLD registry. For .ma,
ANRT's [provider requirements](https://www.registre.ma/prestataire/devenirprestataire)
and published directory establish the local evidence. Labels such as .net.ma
are [registry-defined subextensions](https://www.registre.ma/nom-de-domaine/extensions-descriptive),
not root-zone TLDs; these are out of scope for the first release.

## Before shipping

1. Verify each source's reuse terms and attribution requirements before
   redistribution. Public access alone is not a license. Keep non-cleared
   sources link-only; do not re-export their listings or personal contacts.
2. Build a reproducible IANA snapshot, then pilot regulator-authorized .ma
   providers. Include source versions, retrieval times, coverage, and
   artifact digests in the manifest. Expand to other registries individually
   when an authoritative, reusable list can be verified.
3. Validate unique extension keys, country joins, duplicate organisations,
   provenance for each authorization, active versus historical status, and
   generic extensions with no country link. Incomplete foreign coverage must
   be explicit; it must not produce invented authorizations.
4. Export linked JSON and SQL datasets alongside, not in place of, geography.
   Test representative queries such as a country's extensions and a TLD's
   verified registrars before publishing.

## First export: extensions only

The next patch, **v0.2.1**, exports the active root delegations as
`domain_extensions.json` and a `domain_extensions` SQL table. Download the
official IANA JSON snapshot into the ignored source directory before exporting:

```sh
curl --fail --show-error --silent --location --proto '=https' \
  https://data.iana.org/TLD/v1/tlds.json \
  --output tmp/sources/iana-tlds.json
./platform.sh release patch --preview
```

Retain the exact input locally if the snapshot must be reproduced. The
manifest records the upstream generation timestamp and source digest.
The initial implementation exports only normalized factual fields:
`name` (lowercase ASCII DNS label, without a dot), `unicode_label` (when
provided), `kind` and nullable `country_code`. Use IANA's explicit
ISO territory when supplied; for an ASCII country-code label, use its
two-letter designation only if that country is present in Geo Catalog,
with [.uk](https://www.iana.org/domains/root/db/uk.html) explicitly joined
to ISO `GB`. Generic or unresolved extensions have no country link.

The [IANA licensing statement](https://www.iana.org/help/licensing-terms)
identifies only Protocol Registries for its CC0 dedication; it is not a
blanket DNS JSON license. The upstream bytes, manager records, provider lists,
and contact data are not re-exported. Registrar and authorization tables
remain future, separately sourced work; do not read this dataset as a
directory of registrars or as evidence that a domain is available to buy.
