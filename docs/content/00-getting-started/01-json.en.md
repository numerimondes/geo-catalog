# Use JSON datasets

Each JSON dataset is an array of records. Relationships are represented by identifiers, not by array positions.

## Find a country

Download `countries.json` as described in [Download Geo Catalog](00-download.en.md).

```javascript
import { readFile } from "node:fs/promises";

const countries = JSON.parse(
  await readFile("countries.json", "utf8")
);

const country = countries.find(item => item.code === "MA");

console.log(country?.label?.en); // Morocco
console.log(country?.calling_code); // 212
```

### Localized names and fallbacks

Names are keyed by language. A localized name may be missing, so provide a fallback.

```javascript
const name = country?.label?.fr
  ?? country?.label?.en
  ?? country?.code;
```

## Find languages used in a country

Download `languages.json` and `territory_languages.json` from the same release.

```javascript
const languages = JSON.parse(
  await readFile("languages.json", "utf8")
);
const relationships = JSON.parse(
  await readFile("territory_languages.json", "utf8")
);

const byCode = new Map(languages.map(row => [row.code, row]));

const codes = new Set(
  relationships
    .filter(row => row.country_code === "MA" && row.language_code)
    .map(row => row.language_code)
);

const results = [...codes]
  .map(code => byCode.get(code))
  .filter(Boolean);

console.log(results.map(language => language.label.en ?? language.code));
```

The relationship rows provide source evidence. Multiple sources may report the same language. Do not interpret a country's associated languages as the language preference of any particular person.

[Dataset reference](../10-references/00-datasets.en.md) lists the available join keys and source-specific fields.
