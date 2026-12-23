# Domain extensions and registrars

A domain extension is the last part of a name, such as `.ma` or `.com`. The registry runs the extension. A registrar registers domain names for customers.

## Extensions

Tags with domain data include `domain_extensions.json` and a matching SQL table. They list active top-level extensions from the [IANA root-zone snapshot](https://www.iana.org/domains/root/files). The manifest records when IANA generated the source.

| Field | Meaning |
| --- | --- |
| `name` | Lowercase ASCII DNS label, without the leading dot. |
| `unicode_label` | The Unicode form when IANA supplies one. |
| `kind` | Generic, country-code, special-use or test. |
| `country_code` | Country or territory code when there is a verified link. This field is otherwise empty. |

`.ma` and `.المغرب` link to Morocco. `.com` is generic: the registry's location does not make it a country extension. Labels such as [`.net.ma`](https://www.registre.ma/nom-de-domaine/extensions-descriptive) are subdivisions of `.ma`, not top-level extensions, and are not in this list.

## Find a provider by country

Start with the country code to find its extensions. Where we have verified an official directory, the extension links to the registry or authority responsible for that list:

| Country | Extension | Official directory |
| --- | --- | --- |
| Morocco | `MA` → `.ma` | [ANRT declared providers](https://www.anrt.ma/open-data) |
| France | `FR` → `.fr` | [Afnic registrar directory](https://www.afnic.fr/noms-de-domaine/tout-savoir/annuaire-bureaux-enregistrement/) |
| United Kingdom | `GB` → `.uk` | [Nominet list of registrars](https://registrars.nominet.uk/uk-namespace/registrar-agreement/list-of-registrars/) |

`domain_provider_directories.json` provides the extension key, source URL, source name and date checked. The links are data, not rules for particular countries in an application. A missing directory means we have not verified a source; it does not mean the extension has no providers.

## Registrars

A registrar's ID and registry status do not establish which extensions it can sell. IANA maintains the [registrar ID register](https://www.iana.org/assignments/registrar-ids). For a specific extension, the relevant source is its own registry or authority.

Tags with registrar data include `domain_registrars.json` and a matching SQL table. Each row has an IANA ID (`iana_id`), the registrar name (`name`) and the status recorded by IANA (`source_status`). The register retains accredited and terminated entries. Reserved IDs, contact details and service URLs are not included. The source data are covered by [IANA's CC0 terms for its protocol registries](https://www.iana.org/help/licensing-terms).

The next step is to add the providers listed for each extension where the official source can be reused. Those records will carry their source and a verification date. For now the catalogue links to directories; it does not copy the lists or report domain availability.
