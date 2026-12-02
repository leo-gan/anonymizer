# Monorepo Architecture & Internal Design

This document details the architectural decisions, pipeline workflows, and core algorithms powering **PDF Anonymizer**.

---

## Monorepo Architecture

PDF Anonymizer separates the underlying processing logic (SDK) from the command-line entry points. This decoupled design ensures the core library can be embedded into server APIs or automated data workflows without bringing along CLI dependencies.

```
                  +--------------------------------+     +---------------------------+
                  |     pdf-anonymizer-cli         |     |   pdf-anonymizer-api      |
                  |  (Typer CLI)                   |     |   (FastAPI; core only)    |
                  +---------------+----------------+     +-------------+-------------+
                                  |                                    |
                                  +----------------+-------------------+
                                                   v
                  +--------------------------------+
                  |     pdf-anonymizer-core        |
                  |  (SDK, merge, mapping, files)  |
                  |  + Rust _native (fallback Py)  |
                  +---------------+----------------+
                                  |
         +------------------------+------------------------+
         |                        |                        |
         v                        v                        v
+------------------+     +----------------+       +--------------------+
|    id-extract    |     |   LLM Router   |       |  anonymizer-vault  |
| Rust regex+chk   |     | & API Adapters |       |  & Mapping Engine  |
+------------------+     +----------------+       +--------------------+

Standalone zero-Python binaries (same Rust crates, no Python runtime):
  id-extract (crates/id-extract-cli)          — scan, scrub, deanonymize, vault
  anonymizer-server (crates/anonymizer-server) — axum regex-only HTTP sidecar
```

`id-extract` finds structured identifiers via a linear-time Rust `regex::RegexSet` engine (`crates/id-extract-core`) and returns character offsets without modifying text. Core merges those hits with later recognizers, then maps and replaces via compiled Rust `_native` kernels (`crates/anonymizer-core-rs` and `crates/anonymizer-vault`) with a transparent pure-Python fallback (`ANONYMIZER_PURE_PYTHON=1`). LLM adapters, PyMuPDF PDF extraction/OCR/redaction, `python-docx`, `openpyxl`, and GLiNER remain in Python. The extractor default is every bundled country (`countries="all"`).

---

## The Processing Pipeline

When you run `pdf-anonymizer run`, the system executes the following sequential steps:

```mermaid
graph TD
    File[Input File: PDF, MD, TXT, CSV, XLSX] --> Ext[Text Extractor]
    Ext -->|Markdown Converter| RawMD[Raw Markdown String]
    RawMD --> Chunk[Text Chunking]
    Chunk --> Regex[id-extract Rust regex + checksums]
    Chunk --> LLM[LLM Entity Identification]
    Regex --> Merge[Merge detections]
    LLM --> Merge
    Merge --> Gaz[Keep-list / deny-list]
    Gaz --> Cons[Base Form Consolidation]
    Cons --> MapGen[Placeholder Mapping Generator]
    MapGen --> Ops[Per-type operators]
    Ops --> Repl[Span-based replacement]
    Repl --> Output[Anonymized Markdown and JSON map]
    Output --> Verify[Residual leftover scan]
    Output --> Risk[Linkage-risk score]
```

### Text Extraction & PDF Conversion
*   Instead of traditional OCR or layout-unaware PDF parsing, the project uses `pymupdf4llm` to convert PDF files into clean, readable **Markdown**. This retains tables, headings, and lists in a structured text layout that LLMs can parse with higher accuracy.
*   A PDF with pages and no text layer is a hard error. `--ocr` runs Tesseract through PyMuPDF and writes word boxes to `*.anonymized.layout.json` so a later native-PDF redact pass can use the same spans. OCR is slower and less accurate than a real text layer.
*   Optional local span NER (`[ner]` extra, GLiNER on CPU) is the semantic stage for `best-speed` / `best-cost` when installed. `best-quality` may run it first and still calls the LLM for identity clues. No extra keeps the LLM `best-speed` path.
*   A **recognizer** is one detector (regex, optional local NER, language model, deny-list). Each entity stores `source` (which recognizer) and `score` (that recognizer’s 0–1 hint). Regex checksum failures are `TYPE_LIKE` at 0.55. `--min-confidence` (default 0) can drop weak hits. Scores are not calibrated probabilities. See [Terminology](terminology.md#recognizer-source-and-score).
*   Optional HTTP service is a **separate package** (`pdf-anonymizer-api`) that calls core only. Dockerfile and compose live in that package and bind `127.0.0.1:8000`. No authentication.
*   Residual reports stay report-only unless you opt in: `pdf-anonymizer apply` or `run --apply-residuals` rewrites accepted leftovers with the same span engine.
*   For Markdown and Text files, standard file reads are executed.
*   CSV and Excel skip this loader. See [Table path](#table-path-csv-excel).
*   Word `.docx` skips this loader. See [Word path](#word-path-docx).

### Native PDF write
*   Markdown remains the default output for a PDF input.
*   `--output-pdf` opens the source with PyMuPDF, finds each original with `search_for`, adds a redaction annotation, then `apply_redactions`. That excises the old glyphs from the content stream. It is not an overlay-only black box.
*   The reversible mode writes the stand-in (`EMAIL_1`) into the redaction. `--redact` fills the box black and does not write a stand-in. Deanonymize cannot restore a redacted page.
*   Every native write sanitizes `/Info`, XMP, embedded files, leftover annotations, and optional-content groups, and saves with `garbage=4` (no incremental `/Prev` history).
*   Rasterize-and-rebuild is the scan fallback, not the digital default. Images, form fields, and some vector drawings can still leak. This is not a legal de-identification certificate.

### Semantic Chunking
*   Depending on the `--characters-to-anonymize` parameter (default `100,000` characters), the text is sliced into chunks via `split_text_safe`:
    *   **Markdown/PDF**: Uses `langchain_text_splitters.MarkdownTextSplitter` to avoid cutting headers or code blocks midway.
    *   **Text/Fallback**: Uses `langchain_text_splitters.RecursiveCharacterTextSplitter`.
    *   **Separator-free runs**: Oversized runs without whitespace or newlines are sliced directly in $O(N)$ instead of falling back to LangChain's character-by-character `""` split, avoiding multi-gigabyte temporary string allocations.
*   This keeps individual requests within LLM token constraints and bounds memory footprints.

### Linkage-risk report
*   After masking, the CLI scores clumps of stand-in types in the same passage (job + company + place).
*   Result is `data/stats/<stem>.risk.json` (`high` / `medium` / `low`). The file is not rewritten. `pdf-anonymizer report` runs the same score later.

### Residual check (after replacement)
*   The CLI re-runs the cheap regex pass on the masked text (unless `--no-verify`).
*   Stand-in labels (`PERSON_1`, `IBAN_LIKE_1`) are ignored. Leftover emails or numbers are written to `data/stats/<stem>.residual_pii.json`.
*   The file is not rewritten. `--verify-llm` adds an optional second read by the language model. `pdf-anonymizer verify` runs the same scan later.

### Regex first pass (with checksums)
*   Each chunk is scanned with the linear-time Rust `id-extract` pattern library (`regex::RegexSet`, 146 patterns across 38 countries plus universal and opt-in catalogs).
*   A hit that has a registered check digit (26 validators: card Luhn, IBAN mod-97, Verhoeff, VIN, national checks) is relabeled ``TYPE_LIKE`` if that check fails (for example ``IBAN_LIKE``), or dropped for strict bare-digit types. A verified hit keeps the real type and wins if both labels appear for the same span. Listing ``IBAN`` in ``--anonymized-entities`` also includes ``IBAN_LIKE``.

### LLM Entity Identification
*   Each chunk is sent to the selected LLM provider along with the chosen prompt.
*   The LLM returns structured JSON lists of detected entities, specifying their direct text and their base entity type (e.g. `PERSON`, `ORGANIZATION`, `DATE`, `LOCATION`).
*   The **detailed** prompt also asks for **identity clues**: phrases that point to one person without writing their name. If the model knows who is meant, it uses type `PERSON` and puts the name in `base_form`. If it does not know the name, it uses type `INDIRECT`. The **simple** prompt does not ask for this. See [Lecture 9: Indirect Identifiers](../101/how-different.md#2-indirect-identifiers-in-unstructured-text).

### Base Form Consolidation
To solve coreference problems (e.g. associating "Dr. Smith", "Smith", and "Dr. John Smith" to the same individual):
*   The system extracts all entity `base_form` suggestions.
*   It sorts base forms by length (descending) and merges shorter matching forms into their longer canonical representation.

### Placeholder Mapping Generation
*   Standard placeholders are created using the entity type and an incremental count (e.g., `PERSON_1`, `PERSON_2`).
*   **Variations Handling**: If an entity is a partial or varied reference of a base form (e.g. "John" vs. "John Doe"), a sub-variant placeholder is generated (e.g., `PERSON_1.v_1`). This tracks how the text refers to the individual without losing syntactic differences.

### Span-based replacement
*   Mentions are located in the full document with word-boundary rules via single-pass `aho-corasick` in `crates/anonymizer-core-rs` (or `str.find` boundary checks in the pure-Python fallback).
*   Overlapping hits are resolved longest-first (`John Doe` wins over the inner `John`) in $O(S \log S)$ time (`BTreeMap` in Rust; `bisect_right` in Python).
*   Replacements are emitted in a single forward pass. For multi-hundred-megabyte plain text files, `spans.replace_entities_file` streams chunk-by-chunk with an overlap lookahead window in bounded memory.

### Per-type operators
*   Default write is still `replace` (`PERSON_1`).
*   `--operator TYPE=mask|hash|generalize|shift|fake|encrypt` changes how that type is written. `CREDIT_CARD_LIKE` follows `CREDIT_CARD`. `encrypt` is AES-256-GCM (`ENC1_…`), reversible with a secret, and those originals are omitted from the mapping file.
*   `fake` is seeded (`--fake-secret` / `ANONYMIZER_FAKE_SECRET`) so the same person always gets the same invented name.
*   Two dates that both become `2019` cannot both be restored uniquely.

### Keep-list and deny-list
*   Keep-list phrases stay visible even if regex or the model found them.
*   Deny-list phrases become `CUSTOM_n` even if detection missed them.
*   Keep wins if the same phrase is on both lists.

### Cross-document maps
*   `--mapping-in` seeds placeholder counts from an existing map (plaintext or encrypted).
*   Files in one `run` share the growing map so Ada stays `PERSON_1`.

### Regex-only / offline
*   `--no-llm` or `-p regex-only` skips the language model. Regex, checksums, operators, leftover scan, and risk still run. Names and identity clues are missed.

### Encrypted mapping
*   Default remains plaintext `*.mapping.json`.
*   A passphrase (`--mapping-passphrase` / `ANONYMIZER_MAPPING_KEY`) writes AES-256-GCM + Argon2id `*.mapping.json.enc`. The source file SHA-256 and schema version are bound as GCM AAD. Mapping files (plain or locked) are written atomically as mode `0600`.
*   `--ephemeral-mapping` keeps the vocabulary in process memory only.
*   `deanonymize` decrypts with the same key. `--source-sha256` rejects a map locked for a different file.
*   Design, threat model, trade-offs, and test notes: [Mapping encryption](mapping-security.md).

### HIPAA coverage aid
*   `--entity-profile hipaa-safe-harbor` (and `prompts.hipaa`) asks for the identifier *classes* that apply to text and applies year-only dates, ZIP3, age `90+`.
*   This is an aid, not a compliance certificate. Pixels in photos are not hidden.

### TAB-style eval harness
*   `tests/eval/` scores mention-level and entity-level recall, split by direct vs quasi identifiers.
*   `scripts/eval_tab.py` runs the mini fixture. Tests and scripts only — no product change.

### Table path (CSV / Excel)
*   `.csv` and `.xlsx` never enter `load_and_extract_text_from_file`. `tables.load_table` walks cells; apply writes cells. The file is not flattened into one replacement buffer.
*   **Regex** runs in batched native calls (`id_extract.extract_many`) on `text` and formula-cached strings only. Number and date cells skip regex so employee IDs and quantities are not shredded.
*   **LLM** sees row-addressed batches (`[Sheet!A2] Name: …`), including serialized number/date cells. A hit is kept only if `locate_spans` finds it in some cell.
*   **Apply** is `replace_entities` on each cell's `search_text` with the same `entity["text"]` list the text engine uses. For CSV files above the 50 MiB / 500,000-cell in-memory cap, `tables.stream_anonymize_csv_file` streams row-by-row via the Rust `csv` crate in constant memory.
*   **Review flatten** (`v1 | v2 | …`, blank line after every row) is what `anonymize_file` returns for tables. `verify` and `report` score that flatten, not raw CSV bytes.
*   Excel writes cached values only (no formulas). Charts, comments, headers/footers, validation lists, defined names, and hyperlinks are left as-is.
*   Default table mode is cell-level pseudonymization. Passing `--k` enables optional table-only $k$-anonymity generalization/suppression (`table_privacy.py`, accelerated by pre-interned integer-ID equivalence-class search in `crates/anonymizer-core-rs`) with prosecutor risk, $\ell$-diversity, and $t$-closeness reporting (`*.table_privacy.json`). That mode applies only to CSV/Excel, not prose documents.

### Word path (DOCX)
*   `.docx` never enters `load_and_extract_text_from_file`. `word.load_docx` walks visible paragraph text in the main document, headers, footers, footnotes, endnotes, comments, and glossary parts; apply writes those same nodes. Field codes (`w:instrText`) and external hyperlink targets are separate blocks.
*   **Regex** runs in batched native calls (`id_extract.extract_many`) on the concatenated visible text of each paragraph (runs are joined so `jane` + `@` + `acme.com` is one email).
*   **LLM** sees the part-wise flatten. A hit is kept only if `locate_spans` finds it in some block.
*   **Apply** is `replace_entities` on each block's `search_text` with the same `entity["text"]` list the text engine uses. Replacement text is written into the first `w:t` of the paragraph; later runs are cleared. Intra-run formatting after the first run is not preserved.
*   **Review flatten** (`# Part: /word/document.xml` then paragraphs) is what `anonymize_file` returns for Word. `verify` and `report` score that flatten, not the ZIP bytes.
*   Tracked-change deletions (`w:del`) are skipped. Images, alt text, core properties (author), charts, and embedded objects are left as-is.
*   `.doc`, `.docm`, `.dot`, `.dotm`, and `.dotx` are rejected.

---

## Reversibility & The Mapping Engine

When executing `pdf-anonymizer deanonymize`, the recovery engine performs the following tasks:

### Bidirectional Mapping Compatibility
*   It accepts both current format (`placeholder -> original_value`) and legacy format (`original_value -> placeholder`) mapping tables by automatically detecting matching regex structures.

### Dynamic Wildcard Reversion
*   When replacing placeholders, it matches the base placeholder and any sub-variants dynamically using a regular expression:
    ```regex
    \bPLACEHOLDER_(?:\.v_\d+)?\b
    ```
    This ensures `PERSON_1.v_1` and `PERSON_1` are both restored to the same correct original name.

### Statistics & Auditing
After restoration, the engine computes:
*   `unused_mappings`: Placeholders present in the map that were not found in the anonymized text.
*   `not_found_mappings`: Placeholders detected in the text that had no matching entry in the map.
*   These are output to a JSON file in `data/stats/<stem>.deanonymization_stat.json` for validation and compliance auditing.

---

## See Also

- **[Recipes & Common Workflows](recipes.md)** — practical usage of the concepts described here (profiles, caching, debugging, round-trip workflows).
- **[CLI Reference](cli-usage.md)** — full command reference and profiles.
- **[SDK & API Usage](api-usage.md)** — programmatic access to the same engines.
- **[API Reference (auto)](api-reference.md)** — detailed function signatures.
- **[Installation & Setup](installation.md)** — environment and provider setup.
