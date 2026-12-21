# Currencies and minor units (v0.2.0)

Keep the currency catalogue separate from geography. Use a currency's ISO 4217
code as its key, and country or territory codes as the keys of explicit usage
records. Currency membership is many-to-many: one currency can be used by
multiple territories and one territory can use multiple currencies. Preserve
effective dates and scope when sourced. Do not infer use in a subdivision from
its country unless the data explicitly supports it.

- **Currency:** ISO code, localized label, localized display symbol or
  abbreviation, and standard minor-unit precision. Symbols are display data,
  not identifiers; different currencies can share one.
- **Minor unit:** sourced name by locale and conversion ratio. MAD's dirham
  has 100 centimes; EUR has 100 cents (centimes in common French usage).
  Precision and the local unit name are different fields. Do not invent
  a minor-unit name from precision or assume usably circulating coins.
- **Historical usage:** records have effective dates when available. The
  French franc belongs in historical usage, not as a subdivision of the euro.
- **Sources:** [SIX / ISO 4217](https://www.six-group.com/en/products-services/financial-information/market-reference-data/data-standards.html)
  for codes and standard precision, [Unicode CLDR](https://www.unicode.org/reports/tr35/tr35-numbers.html#Currencies)
  for localized names, symbols and territory usage, and central banks for
  specific minor-unit names or the legal scope of a currency.

**Implemented for v0.2.0:** `currencies.json` contains code, localized labels and symbols, and CLDR decimal precision. `territory_currencies.json` contains effective usage periods. Both have matching tables in the SQL exports. No fields are added to the published v0.1.2 bundle.

Join `territory_currencies.currency_code` to `currencies.code` and, where assigned, join `country_code` to `countries.code`. An unmatched historical or aggregate area keeps its CLDR `source_territory_code` without acquiring a modern country identity. The public export does not attach a suppressed source area to another country’s historical currency timeline. These are reference data, not exchange rates.

For a date lookup, use `valid_from <= date` and `valid_through IS NULL OR date <= valid_through`, and filter on `tender` for legal tender. Missing start dates do not prove use at an arbitrary past date. A missing end date means no end is recorded in this snapshot. The boundaries are CLDR local calendar dates, with upstream time zones preserved. Overlapping rows are intentional. 1970 is a coverage objective, not a default date: verified earlier periods are retained.

The export currently uses Unicode CLDR only and includes its license notice. The separate SIX historical list, sourced names of minor units, subdivisions, and a dedicated date selector in TBR are not part of this first export.
