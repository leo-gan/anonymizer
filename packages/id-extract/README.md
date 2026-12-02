# id-extract

Find structured identifiers in text using a linear-time Rust regex engine (`regex::RegexSet`) and 26 native check-digit validators. Zero runtime dependencies; ships prebuilt `cp310-abi3` wheels for Linux, macOS, and Windows (Python 3.10+). Returns character offsets without replacing values or opening files.

```bash
pip install id-extract
```

```python
from id_extract import extract, extract_many

for hit in extract("ABN 51 824 753 556 and ada@example.com"):
    print(hit["type"], hit["text"], hit["start"], hit["end"])

# Batch-scan many strings (CSV cells, log lines) in a single GIL-releasing native call
batch_hits = extract_many(["user@example.com", "DE89370400440532013000"])
```

The default is every bundled country. Narrow the set with `countries=["AU", "GB"]`. `UK` is accepted as `GB`. State, provincial, and industry patterns stay off until you pass `opt_in="all"` or a list of keys.

A standalone zero-Python `id-extract` binary (`scan`, `scrub`, `deanonymize`, and `vault encrypt|decrypt|inspect`) is also published on [GitHub Releases](https://github.com/leo-gan/anonymizer/releases) for Linux, macOS, and Windows.

Full guide, including check-digit algorithms and one page per country with official sources:

- [id-extract overview](https://leo-gan.github.io/anonymizer/id-extract/)
- [Install and API](https://leo-gan.github.io/anonymizer/id-extract/api/)
- [Check-digit algorithms](https://leo-gan.github.io/anonymizer/id-extract/checksums/)
- [Country catalog (38 countries)](https://leo-gan.github.io/anonymizer/id-extract/countries/)
- Example: [Australia (ABN, TFN)](https://leo-gan.github.io/anonymizer/id-extract/countries/au/)
- [Anonymization Handbook](https://leo-gan.github.io/anonymizer/101/)

A hit means the text looked like that identifier. It is not a legal determination.
