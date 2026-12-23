# Currencies and minor units

`currencies.json` lists currency codes, names, symbols and decimal places. Names and symbols are keyed by language. A missing symbol or name means the source does not supply it in that language. Symbols are not unique: use the code to identify the currency.

`territory_currencies.json` records when a currency was used in a territory. Both datasets are also available as SQL tables. Join `territory_currencies.currency_code` to `currencies.code`. When a territory matches a Geo Catalog country, `country_code` joins to `countries.code`; otherwise, the original `source_territory_code` is retained without assigning it to a modern country.

## Look up a currency by date

A period starts on `valid_from` and includes `valid_through`, if given. No end date means the source has not recorded one. No start date is not proof that a currency was in use on a particular day. The dates are local calendar dates; the export retains time zone information when the source supplies it.

A territory can have more than one currency on the same date. In France in 2001, for example, the catalogue shows the euro and the French franc. The `tender` field distinguishes legal tender from other recorded uses.

## Coverage

The data come from [Unicode CLDR](https://www.unicode.org/reports/tr35/tr35-numbers.html#Currencies). The catalogue keeps sourced dates before 1970 when available. Decimal places describe the subdivision of the currency, not the local name for that subdivision. Local names for minor units and subnational usage are not included. The catalogue does not publish exchange rates.
