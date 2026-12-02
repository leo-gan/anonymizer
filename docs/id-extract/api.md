# Install and API

## Install

```bash
pip install id-extract
# or
uv add id-extract
```

Zero runtime dependencies. Powered by a compiled Rust linear-time engine (`crates/id-extract-core` using `regex::RegexSet`), distributed as prebuilt PyO3 `cp310-abi3` wheels for Linux (`x86_64`, `aarch64` manylinux), macOS (`arm64`, `x86_64`), and Windows (`amd64`), covering Python 3.10 or newer.

There are no per-country extras. One install ships every bundled country. Select countries when you call `extract` or `extract_many`.

## `extract`

```python
from id_extract import extract

extract(text, patterns=None, *, countries="all", opt_in=None) -> list[Entity]
```

| Argument | Meaning |
|---|---|
| `text` | The string to scan. Offsets are character indexes in this string. |
| `patterns` | Optional linear-time regex map. When given, `countries` and `opt_in` are ignored. |
| `countries` | `"all"` (default), one ISO-2 code, or a list. `UK` is treated as `GB`. |
| `opt_in` | `None` (default) loads no state, provincial, or industry pattern. `"all"` or `True` loads every selective one for the selected countries. A list of keys loads those keys, including broad digit-only patterns. |

Each entity is:

| Field | Meaning |
|---|---|
| `text` | The matched substring |
| `type` | Upper-case key (`ABN_AU`, `IBAN`, `IBAN_LIKE`, …) |
| `base_form` | Same as `text` today |
| `start`, `end` | Character offsets in `text` |
| `score` | `0.95` if a checksum passed, `0.85` if there is no check, `0.55` if the check failed |
| `source` | Always `"regex"` |

Unknown country codes raise `ValueError`.

## `extract_many`

```python
from id_extract import extract_many

extract_many(texts, patterns=None, *, countries="all", opt_in=None) -> list[list[Entity]]
```

Scans an iterable of strings in a single native call while releasing the Python GIL. Returns one `list[Entity]` per input string in order. Prefer `extract_many` over looping `extract` on CSV cells, log lines, or document paragraphs to avoid per-call Python/FFI overhead.

## `patterns` and `available_countries`

```python
from id_extract import available_countries, patterns

available_countries()                 # ['AR', 'AT', 'AU', ...]
patterns(countries=["AU"])            # dict of linear-time regex strings
patterns(countries="all")             # full map, including universal keys
patterns(countries=["US"], opt_in="all")
patterns(opt_in=["LICENSE_IL_US"])    # one broad key, not in "all"
```

`available_opt_in()` lists every opt-in key. The [opt-in catalog](opt-in-us-ca-mx.md) says which keys `"all"` includes.

Universal keys (email, cards, IBAN, …) are always included when you load a country subset.

## Checksums

After a match, a registered extra-digit check may run. For most types a failure does not drop the hit. The type is renamed with the `_LIKE` suffix. The types named in the next paragraph drop a failed check, because the shape alone is a common digit or character run.

Types with a check today: `CREDIT_CARD`, `IBAN`, `VIN`, `MEDICAL_NPI_US`, `SIN_CA`, `DNI_ES`, `NIE_ES`, `RESIDENT_ID_CN`, `AADHAAR_IN`, `CPF_BR`, `CODICE_FISCALE_IT`, `PESEL_PL`, `RTN_US`, `CUSIP_NNA`, `PHN_BC_CA`, `CLABE_MX`, `DEA_US`, `PERSONALAUSWEIS_DE`, `ACN_AU`, `MEDICARE_AU`, `NHS_GB`, `UEN_SG`, `HETU_FI`, `NATIONAL_ID_TH`, `NATIONAL_ID_TR`, `STEUER_ID_DE`.

`RTN_US`, `CUSIP_NNA`, `PHN_BC_CA`, `CLABE_MX`, `ACN_AU`, `MEDICARE_AU`, `NHS_GB`, `UEN_SG`, `NATIONAL_ID_TH`, `NATIONAL_ID_TR`, and `STEUER_ID_DE` drop a failed check. The other checked types keep the hit and add `_LIKE`. See [Check-digit algorithms](checksums.md) for the mathematical details and rationale.

## Filter used by the anonymizer

`pdf-anonymizer-core` still imports `filter_regex_patterns` from this package. `None` or an empty list means the full map, which matches the historical CLI default.

## Standalone Zero-Python CLI Binary

Each [GitHub Release](https://github.com/leo-gan/anonymizer/releases) ships a standalone native `id-extract` binary (`crates/id-extract-cli`, ~2.9–4.3 MiB, no Python required) for Linux (`x86_64`, `aarch64`), macOS (`aarch64`), and Windows (`x86_64`). You can also build it from source with `cargo build --release -p id-extract-cli`.

Subcommands:

- `id-extract scan [FILE|-]` — scan a file or stdin (`--countries`, `--opt-in`, `--format json|jsonl|table`, `--line-by-line` streaming for logs/NDJSON).
- `id-extract scrub [FILE|-]` — regex-only reversible replacement, masking, or deterministic `ENC1_` encryption (`-o`, `-m`/`--mapping-out`, `--min-confidence`, `--operator TYPE=replace|mask|encrypt`, `--mapping-passphrase` / `--passphrase-env`).
- `id-extract deanonymize <FILE|-> <MAPPING>` — restore placeholders and `ENC1_` tokens using plaintext or v1/v2 encrypted mapping envelopes (`--source-sha256`, `--encrypt-secret`, wire-compatible with `pdf-anonymizer`).
- `id-extract vault encrypt|decrypt|inspect` — lock, unlock, or validate encrypted mapping envelopes directly in locked native memory (`mlock` + `MADV_DONTDUMP` + `zeroize`).

```bash
# Stream-scan a log file as JSONL
id-extract scan app.log --countries US,GB --line-by-line --format jsonl

# Scrub stdin and write an Argon2id-encrypted mapping using ANONYMIZER_MAPPING_KEY
ANONYMIZER_MAPPING_KEY='a long secret' id-extract scrub notes.txt \
  -o notes.scrubbed.txt -m notes.mapping.json.enc --passphrase-env ANONYMIZER_MAPPING_KEY
```

## Version

`id-extract` versions independently of `pdf-anonymizer-*`. This documentation describes the package as published from this monorepo.
