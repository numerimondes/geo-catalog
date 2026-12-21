# Sources and refresh

## Sources

- [GeoNames](https://www.geonames.org/export/) (CC BY 4.0): countryInfo.txt, admin1CodesASCII.txt, cities500.zip and alternateNamesV2.zip. The city extract is not an exhaustive settlements list.
- [Glottolog CLDF](https://github.com/glottolog/glottolog-cldf) (CC BY 4.0): cldf/languages.csv and cldf/values.csv, saved as glottolog-languages.csv and glottolog-values.csv.
- [Unicode CLDR](https://github.com/unicode-org/cldr) (Unicode 3.0): common/supplemental/supplementalData.xml as cldr-supplementalData.xml, and common/main/LANGUAGE.xml as cldr-LANGUAGE.xml for each requested locale.

- [Google libphonenumber v9.0.45](https://github.com/google/libphonenumber/tree/v9.0.45) (Apache 2.0): the pinned [telephone metadata](../data/telephony/libphonenumber-v9.0.45/PhoneNumberMetadata.xml) and its [license](../data/telephony/libphonenumber-v9.0.45/LICENSE) are bundled in the repository for offline exports. Only each geographic territory’s `id` and `countryCode` are used.

Each release manifest records the exact source digests, selected outputs, and language coverage. Sources are never altered by the exporter. Language usage is unknown when sources provide insufficient evidence. An unlabeled source name is stored under und; absent translations are not fabricated.

## Census publication calendar

A **population census** (French: *recensement de la population*) is an official
operation to count and describe the people in a defined area at a reference
date. A population and housing census also covers dwellings. The reference
date, the date results are released, and any announced future census are
separate facts. An announced census is not an announced publication date.

- [UNSD census calendar](https://unstats.un.org/unsd/demographic-social/census/censusdates/)
  provides the common international calendar.
- The [UN directory of national statistical offices](https://unstats.un.org/home/nso_sites/)
  identifies national authorities. An office homepage is not necessarily a
  direct census-results link.
- Verified national publications, such as the HCP release, are recorded
  separately in [the source registry](../data/census-sources.json).
- The [country index](../data/census-countries.json) covers all Geo Catalog
  country and territory codes. [Reviewed name aliases](../data/census-country-aliases.json)
  connect source labels to catalogue codes. Unknown dates and unmatched rows
  remain explicit; no date is inferred from a prior cycle.

```sh
./platform.sh calendar
./platform.sh calendar --refresh
./platform.sh calendar --refresh --write-registry
```

The collector requires curl. `--refresh` explicitly checks sources and writes
snapshots and a preview index under `tmp/census/`. Add `--write-registry` to
update the tracked world index in `data/`. There is no fixed polling interval:
use announced dates to plan future checks. An unannounced date does not trigger
a scheduled download.

Downloads retry automatically and can use an official mirror. An operator can
configure `GEO_CATALOG_HTTPS_PROXY` as a last resort; HTTPS certificate checks
remain enabled. Failed or unrecognized downloads leave the prior snapshot
intact. The collector does not replace place populations or publish a release.

### Catalogue scope

Geo Catalog does not list or recognize the Polisario Front as a sovereign
state. Territory names and codes retained from upstream statistical sources
are reference identifiers; their inclusion does not imply recognition or a
position on sovereignty.
