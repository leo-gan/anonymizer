# Recipes & Common Workflows

Task-oriented CLI and SDK workflows for `pdf-anonymizer`.

| Category | Recipes |
|---|---|
| **Local, offline, and round-trip** | [What the program sends](#what-the-program-sends) · [Local Ollama](#fully-local-private-anonymization-ollama) · [Regex-only / offline](#regex-only-offline-no-language-model) · [Local span NER](#use-local-span-ner) · [External AI round-trip](#anonymize-send-to-external-ai-service-deanonymize-locally) |
| **File formats and scale** | [OCR a scanned PDF](#ocr-a-scanned-pdf) · [Write a native PDF](#write-a-native-pdf) · [CSV / Excel rosters (`--k`)](#anonymize-a-csv-or-excel-roster) · [Word `.docx`](#anonymize-a-word-document) · [Very large documents](#processing-very-large-documents) |
| **Detection and operators** | [Keep/deny lists](#keep-some-phrases-always-hide-others) · [Cross-file stand-ins](#keep-the-same-stand-in-across-files) · [Drop low-score hits](#drop-low-score-hits) · [Checksum `_LIKE` hits](#wrong-looking-numbers-are-not-treated-as-found) · [Entity filter](#anonymize-only-specific-entity-types) · [Identity clues](#hide-identity-clues-not-only-names) · [Country filter](#limit-national-id-regexes-to-some-countries) · [Operators](#choose-how-a-type-is-written-mask-year-hash) · [HIPAA aid](#hipaa-safe-harbor-coverage-aid) · [Span replacement](#replacement-is-by-span-not-a-blind-search) · [Custom regex (SDK)](#advanced-custom-first-stage-regex-sdk-only) |
| **Verification, eval, and ops** | [Linkage risk](#score-leftover-identity-clumps-linkage-risk) · [Residual check & apply](#check-the-masked-file-for-leftovers) · [Caching & `purge`](#llm-response-caching) · [Profiles & SDK pipeline](#choose-and-override-configuration-profiles) · [Deanonymization stats](#working-with-mapping-files-and-deanonymization-statistics) · [TAB & gold-corpus eval](#score-a-gold-fixture-tab-style-eval) · [Logs & HTTP service](#debugging-logs-observability) |

## What the program sends

The program does not send usage data, and it does not upload logs. The command line writes `app.log` in the working directory.

Document text leaves the machine only in a call to a language-model provider. The default profile is `best-speed`, and its model name is `gemini-2.5-flash`. Without the `ner` extra, a normal run sends each chunk to Google when `GOOGLE_API_KEY` is set. With that extra, `best-speed` uses local span NER and skips the remote call. The recipe below, `--no-llm`, and an `ollama/` model name keep the text on this machine. The first local span-NER run can download model weights from Hugging Face. An install without the `ner` extra does not download a model.

Each GitHub Release includes the wheels and a `SHA256SUMS` file. Compare a downloaded file with that list. The release workflow signs a build attestation for those wheels, which is a signed record that this workflow built them. PyPI stores a publish attestation on each uploaded file.

---

## Fully Local & Private Anonymization (Ollama)

Run everything on your own machine so no document data ever leaves your computer.

**Prerequisites**

- Ollama installed and running (`ollama serve`)
- A model pulled, e.g. `ollama pull phi4-mini` or `gemma:7b`

**CLI**

```bash
pdf-anonymizer run contract.pdf \
  -p best-speed \
  --model-name "ollama/phi4-mini"
```

**SDK (Python)**

```python
from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.prompts import detailed
from pdf_anonymizer_core.conf import get_config_for_profile, ConfigProfile

config = get_config_for_profile(ConfigProfile.BEST_SPEED, model_name="ollama/phi4-mini")

anonymized, mapping = anonymize_file(
    file_path="contract.pdf",
    characters_to_anonymize=config.chunk_size,
    prompt_template=detailed.prompt_template,
    model_name=config.model_name,
    chunk_overlap=config.chunk_overlap,
    max_retries=config.max_retries,
    base_retry_delay=config.base_retry_delay,
    max_retry_delay=config.max_retry_delay,
)
```

**Notes**
- The `ollama` extra must be installed: `pip install "pdf-anonymizer-core[ollama]"` (or use the dev workspace).
- `OLLAMA_HOST` can be set in your `.env` if Ollama is not on the default localhost:11434.
- All processing (including LLM calls) is local.

---

## Regex-only / offline (no language model)

Air-gapped machines, structured logs, or a cheap first pass: skip the model. Only the linear-time Rust regex stage (`id-extract`) runs. Checksums (`IBAN_LIKE_1`), `--countries`, `--operator`, leftover scan, and linkage-risk still run. **Names and identity clues will be missed.**

**CLI**

```bash
pdf-anonymizer run access.log --no-llm
# or
pdf-anonymizer run access.log -p regex-only
```

No API key is required. `--verify-llm` is ignored in this mode so the process stays offline.

**SDK (Python)**

```python
from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.conf import get_config_for_profile, ConfigProfile

config = get_config_for_profile(ConfigProfile.REGEX_ONLY)
anonymized, mapping = anonymize_file(
    file_path="access.log",
    characters_to_anonymize=config.chunk_size,
    prompt_template="",
    model_name=config.model_name,
    chunk_overlap=config.chunk_overlap,
    regex_patterns=config.regex_patterns,
    use_llm=False,
)
```

`use_llm` defaults to True. Existing callers are unchanged.

---

## Anonymize → Send to External AI / Service → Deanonymize Locally

The classic reversible workflow: protect the original data, let an untrusted system (public ChatGPT, Claude, a third-party analysis service, translation pipeline, etc.) work on the masked version, then recover the real values locally.

**Step-by-step**

1. Anonymize locally (or with a trusted key):

   ```bash
   pdf-anonymizer run sensitive-report.pdf -p best-quality
   ```

   This produces:
   - `data/anonymized/sensitive-report.anonymized.md`
   - `data/mappings/sensitive-report.mapping.json` (keep this file very secure)

2. Send **only** the `.anonymized.md` file (never the mapping) to the external system or paste it into a public LLM.

3. Receive the processed result (still containing placeholders such as `PERSON_1`, `ORGANIZATION_3.v_1`, etc.).

4. Deanonymize locally:

   ```bash
   pdf-anonymizer deanonymize \
     data/anonymized/sensitive-report.anonymized.md \
     data/mappings/sensitive-report.mapping.json
   ```

   The final restored document appears under `data/deanonymized/`.

You can repeat step 4 any time you receive new output from the external system as long as you still have the original mapping file.

**Tip**: The mapping file is the "key". Anyone who has it can put the real names back. Treat it like a password.

### Lock the mapping file

By default the mapping is plain JSON. That is easy to use and easy to leak. You can lock it with a passphrase. The tool writes `*.mapping.json.enc` (AES-256-GCM, Argon2id, source-file AAD) instead of `*.mapping.json`. Both the locked file and a plaintext mapping are created atomically with mode `0600`.

```bash
pdf-anonymizer run sensitive-report.pdf --mapping-passphrase 'a long secret'
# or set ANONYMIZER_MAPPING_KEY in the environment

pdf-anonymizer deanonymize \
  data/anonymized/sensitive-report.anonymized.md \
  data/mappings/sensitive-report.mapping.json.enc \
  --mapping-passphrase 'a long secret'
```

Without a passphrase, behavior is unchanged: plaintext `*.mapping.json`. An encrypted file cannot be opened without the passphrase. The masked document is still not enough to recover the names.

Do not put the passphrase in the document, the mapping, or the log.

`--ephemeral-mapping` skips `data/mappings/` entirely. Use that when the process will discard the vocabulary and you will not deanonymize later.

`--source-sha256` on `deanonymize` rejects a map that was locked for a different source file (the hash is authenticated inside the envelope). `--mapping-in` does not require a matching hash, because that flag exists to reuse placeholders across documents.

The architecture, threat model, trade-offs, and the tests that demonstrate the old holes versus the fix are in [Mapping encryption](mapping-security.md).

---

## Keep some phrases, always hide others

A keep-list is a file of phrases that must stay visible, even if the tool found them. Use this for your own company name, or for “Apple” when you mean the fruit.

A deny-list is a file of phrases that must be hidden, even if regex and the model missed them.

One phrase per line. Lines starting with `#` are comments. If a phrase is on both lists, **keep wins**.

```text
# keep.txt
Apple
Acme Inc.
```

```bash
pdf-anonymizer run notes.pdf --keep-list keep.txt --deny-list must-hide.txt
```

Deny-list hits become `CUSTOM_1`, `CUSTOM_2`, and so on.

---

## Keep the same stand-in across files

Each file used to start counting at `PERSON_1`. In a batch, Ada could be `PERSON_1` in notes.md and `PERSON_7` in contract.pdf.

`--mapping-in` starts from an existing map. Files in the same `run` command also share the growing map, so Ada stays `PERSON_1` from the first file to the last.

```bash
pdf-anonymizer run day1.md day2.md
# day2 reuses the people found in day1

pdf-anonymizer run day3.md --mapping-in data/mappings/day2.mapping.json
```

Encrypted maps work if you also pass `--mapping-passphrase` (or `ANONYMIZER_MAPPING_KEY`). Each file's mapping file is the combined map up to that file.

---

## Batch Processing Multiple Files

The CLI accepts multiple input paths.

```bash
pdf-anonymizer run \
  reports/q1.pdf \
  notes/meeting-2025-06.md \
  archive/transcript.txt \
  -p best-cost
```

Files in the same `run` **share a growing map**, so Ada stays `PERSON_1` from the first file to the last. Results are written using the original stem name into the conventional output directories (`data/anonymized/`, `data/mappings/`, etc.). Use `--mapping-in` to continue a later batch from an earlier map.

For very large batch jobs you may want to:
- Use the faster/cheaper profile (`best-cost` or `best-speed`)
- Monitor `app.log` (written to the current working directory)
- Run inside a script that collects exit codes

---

## Drop low-score hits

A **recognizer** is one detector that looks at the text. This product runs up to four of them: the regex stage, optional local span NER, the language model, and the deny-list. Each hit it keeps is a **span** (a piece of text plus a type) with two extra fields:

- **`source`** — which recognizer proposed it (`regex`, `ner`, `llm`, or `deny-list`).
- **`score`** — a number from 0 to 1 that *that* recognizer assigned.

The score is a ranking hint, not a probability. `0.85` does not mean “85% chance this is PII.” The language model’s JSON is uncalibrated. The table of numbers lives in [Terminology](terminology.md#recognizer-source-and-score).

Use `--min-confidence` to retain high-confidence structured hits while filtering weaker `_LIKE` matches without editing prompts. Default is accept-all (`--min-confidence 0`). To hide only stronger hits:

```bash
pdf-anonymizer run notes.md --no-llm --min-confidence 0.8
```

On a line such as `Pay DE89370400440532013000 or GB00WEST12345698765432`:

| Text | Source | Score | At `--min-confidence 0.8` |
|---|---|---|---|
| `DE89370400440532013000` (checksum passes) | `regex` | 0.95 | Hidden as `IBAN_1` |
| `GB00WEST12345698765432` (checksum fails) | `regex` | 0.55 | Left visible (`IBAN_LIKE` dropped) |

That can leave a mistyped IBAN on the page. Use the flag when over-redaction is worse than a leftover `_LIKE` number.

A deny-list phrase is re-added *after* the threshold, at score 1.0. `--deny-list` still hides “Ada” even if you also pass `--min-confidence 0.9`. The keep-list still wins if the same phrase is on both lists.

The HTTP `POST /anonymize` response includes the `entities` list so you can see `source` and `score` for each hit. See [HTTP service](http-service.md).

---

## Use local span NER

Names such as “Jane Doe” are not a regex job. The default `best-speed` profile asks a language model. Install the optional extra to do that locally on CPU:

```bash
pip install "pdf-anonymizer-core[ner]"
# or
pip install "pdf-anonymizer-cli[ner]"
```

That extra pulls **PyTorch** and a GLiNER checkpoint (`urchade/gliner_small-v2.1` by default) on first use.

```bash
pdf-anonymizer run notes.md -p best-speed --no-llm --ner
```

`--ner` is implied on `best-speed`, `best-cost`, and `best-quality` once the extra is installed. Speed and cost then skip the language model. Identity clues (“the CEO of Tesla”) stay on the LLM path (`-p best-quality`).

`--no-ner` keeps the LLM `best-speed` path. `--ner` without the extra is an error. Installing the base package without `[ner]` does not change the default or download model weights; see [Evaluation Results](eval-results.md) for benchmark methodology.

---

## OCR a scanned PDF

A PDF that is only pictures of pages has no text layer. `pymupdf4llm` then returns empty Markdown. That used to look like a successful run. It is now a hard error: the CLI exits non-zero and writes no `*.anonymized.md`.

To recover words, install **Tesseract** (a system package, not a pip extra) and pass `--ocr`:

```bash
# Debian/Ubuntu
sudo apt-get install tesseract-ocr
# macOS
brew install tesseract

pdf-anonymizer run scan.pdf --ocr --no-llm
```

That writes the usual anonymized Markdown and mapping, plus `data/anonymized/scan.anonymized.layout.json`. The layout file lists each OCR word and its page box so a later native-PDF redact pass can find the same spans.

**Notes**

- OCR is slower and less accurate than a real text layer. Prefer a digitally created PDF when you have one.
- `--ocr` does nothing extra when the PDF already has extractable text.
- If Tesseract is missing, the error says to install the binary. There is no `[ocr]` wheel today.
- If OCR itself returns nothing, that is also an error, not an empty success file.

---

## Write a native PDF

The default output for a PDF input is still Markdown. That drops layout, fonts, and headers. `--output-pdf` writes a **sanitized native PDF** as well:

```bash
pdf-anonymizer run contract.pdf --no-llm --output-pdf
```

That writes:

- `data/anonymized/contract.anonymized.md` (review / verify / report)
- `data/anonymized/contract.anonymized.pdf` (shareable page)
- `data/mappings/contract.mapping.json`

```bash
pdf-anonymizer deanonymize \
  data/anonymized/contract.anonymized.pdf \
  data/mappings/contract.mapping.json
```

The native write uses PyMuPDF redaction annotations and then `apply_redactions`. That removes the old glyphs from the content stream. It is not a black rectangle drawn on top of selectable text.

`--redact` is a second, **irreversible** mode: the hit becomes a black box and there is no stand-in on the page. Deanonymize cannot put the original words back.

```bash
pdf-anonymizer run contract.pdf --no-llm --redact
```

Every native write also wipes `/Info`, XMP, attachments, leftover annotations, and optional-content groups, and saves a full rewrite (no incremental `/Prev` history).

**Notes**

- This is still reversible pseudonymization when you use `--output-pdf` without `--redact`. It is **not** a legal de-identification certificate.
- Images, form fields, and some drawings can still show a name. Delete those before sharing, or accept the residual.
- `--output-pdf` on a non-PDF input is an error.

---

## Anonymize a CSV or Excel roster

A roster, export, or clinic list is a table. By default the engine walks **cells** and writes a same-format spreadsheet plus a mapping file (reversible cell-level pseudonymization; see the optional `--k` subsection below for table-only $k$-anonymity).

CSV works with the base install. Excel (`.xlsx`) needs the extra:

```bash
pip install "pdf-anonymizer-core[excel]"
# or
pip install "pdf-anonymizer-cli[excel]"
```

**CLI**

```bash
pdf-anonymizer run people.csv
pdf-anonymizer run roster.xlsx
```

That writes:

- `data/anonymized/people.anonymized.csv` (or `roster.anonymized.xlsx`)
- `data/mappings/people.mapping.json`

```bash
pdf-anonymizer deanonymize \
  data/anonymized/people.anonymized.csv \
  data/mappings/people.mapping.json

pdf-anonymizer verify data/anonymized/people.anonymized.csv
pdf-anonymizer report data/anonymized/roster.anonymized.xlsx
```

No new flags are required. `--no-llm`, `--operator`, `--keep-list` / `--deny-list`, `--mapping-in`, and the rest work the same way as on a PDF. Files in one `run` still share a growing map (`people.csv notes.md`).

**Optional k-anonymity (tables only)**

`--k 5` is a separate path. Direct identifiers (email, SSN, phone) still use the usual operators. Columns whose headers are quasi-identifiers (zip, gender, age, birth date, city, state) are generalized or suppressed until every combination of those columns appears at least 5 times. Pass `--quasi-columns zip,gender` to choose the columns. `--sensitive-column diagnosis` is not rewritten; it is used only to report ℓ-diversity and t-closeness.

```bash
pdf-anonymizer run roster.csv --no-llm --k 5 --quasi-columns zip,gender
```

That also writes `data/stats/roster.anonymized.table_privacy.json`. The numbers are prosecutor risk: for a row, risk is 1 divided by how many rows share its quasi-identifier combination. This is an aid for a table release. It is not a certificate. Quasi-identifier cells are not reversible. `--k` on a PDF, Word file, or Markdown file is an error and does not change that file.

**Notes**

- **Formulas are never written back.** Excel: cached values only. A leftover `=A1` would restore a replaced name. CSV: only a cell whose raw value starts with `=` is treated as formula-like and written with a leading `'`. Deanonymize strips that `'` when the remainder still starts with `=`. E.164 phones such as `+1-555-0100` are **not** formulas and are left untouched.
- **Size / RAM.** Hard limits: 50 MiB on disk, 500,000 non-empty cells. Spreadsheets load in memory. Peak for a large `.xlsx` is two live workbooks plus the cell table (hundreds of MiB possible at the cap). This is not the text-chunking path, and that path is not a tested 1 GB stream.
- **Regex skips number and date cells.** Regex runs on text and formula-cached strings only. An undashed numeric ID stored as an Excel number is **missed** on `--no-llm`. Store the dashed form as text, use a deny-list, or keep the language model on. There is no “9-digit integer ⇒ SSN” rule.
- **Stored value, not display format.** A numeric `123456789` with format `000-00-0000` is still seen as `123456789`.
- **Leftover risk.** Charts, comments, headers/footers, data-validation lists, defined names, and hyperlinks are not rewritten. A chart series or a header can still show a name. Delete those before sharing, or accept the residual.
- `.xls`, `.xlsm`, `.ods`, and `.xlsb` are rejected. Re-save as `.xlsx` or export CSV.

**SDK (Python)**

`anonymize_file("people.csv")` still returns a 2-tuple. The string is a row-wise **review flatten** (for verify/risk), not spreadsheet bytes. To write a real `.csv` / `.xlsx`, call `anonymize_tabular_file` and pass `entity_texts` into `save_results`:

```python
from pdf_anonymizer_core.core import anonymize_tabular_file
from pdf_anonymizer_core.utils import save_results

review, mapping, entity_texts = anonymize_tabular_file(
    "people.csv",
    characters_to_anonymize=100000,
    prompt_template="",
    model_name="",
    use_llm=False,
)
# mapping is original → written. Pass the CLI invert into save_results.
save_results(
    review,
    {v: k for k, v in mapping.items()},
    "people.csv",
    entity_texts=entity_texts,
)
```

---

## Anonymize a Word document

A letter, contract, or report is a Word file. The same engine walks **paragraphs** (body, tables, headers, footers, footnotes, comments) and writes a `.docx` plus the usual mapping. This is the same reversible pseudonymization as a PDF.

Word (`.docx`) needs the extra:

```bash
pip install "pdf-anonymizer-core[docx]"
# or
pip install "pdf-anonymizer-cli[docx]"
```

**CLI**

```bash
pdf-anonymizer run letter.docx
```

That writes:

- `data/anonymized/letter.anonymized.docx`
- `data/mappings/letter.mapping.json`

```bash
pdf-anonymizer deanonymize \
  data/anonymized/letter.anonymized.docx \
  data/mappings/letter.mapping.json

pdf-anonymizer verify data/anonymized/letter.anonymized.docx
pdf-anonymizer report data/anonymized/letter.anonymized.docx
```

No new flags. `--no-llm`, `--operator`, `--keep-list` / `--deny-list`, `--mapping-in`, and the rest work the same way as on a PDF. Files in one `run` still share a growing map (`letter.docx notes.md`).

**Notes**

- **Runs are joined before detection.** Word often splits `jane@acme.com` across three runs. The loader concatenates visible `w:t` text in a paragraph so the email is one string. After replacement, the new text is written into the first run and later runs are cleared. Bold or color on those later runs is lost.
- **Headers, footers, comments, and field codes are walked.** External hyperlink targets (`mailto:…`) are rewritten too.
- **Size / RAM.** Hard limits: 50 MiB on disk, 100,000 non-empty paragraphs, fields, and hyperlink targets. The package loads in memory. This is not the text-chunking path, and that path is not a tested 1 GB stream.
- **Leftover risk.** Images, picture alt text, core properties (author / last modified by), charts, and embedded objects are not rewritten. Delete those before sharing, or accept the residual.
- Tracked-change deletions (`w:del`) are skipped so rejected text is not treated as live PII.
- `.doc`, `.docm`, `.dot`, `.dotm`, and `.dotx` are rejected. Re-save as `.docx`. Macro-enabled files are not supported (macros can re-derive PII).

**SDK (Python)**

`anonymize_file("letter.docx")` still returns a 2-tuple. The string is a part-wise **review flatten** (for verify/risk), not Word bytes. To write a real `.docx`, call `anonymize_docx_file` and pass `entity_texts` into `save_results`:

```python
from pdf_anonymizer_core.core import anonymize_docx_file
from pdf_anonymizer_core.utils import save_results

review, mapping, entity_texts = anonymize_docx_file(
    "letter.docx",
    characters_to_anonymize=100000,
    prompt_template="",
    model_name="",
    use_llm=False,
)
save_results(
    review,
    {v: k for k, v in mapping.items()},
    "letter.docx",
    entity_texts=entity_texts,
)
```

---

## Wrong-looking numbers are not treated as found

A digit sequence can match the syntax of a card number, IBAN, or national ID while being a typo, order ID, or synthetic placeholder (`1234-5678-9012-3456`). After the linear-time regex pass matches the shape, the detector runs a native checksum validator where a standard check digit exists (26 validators total — Luhn for cards, ISO 13616 mod-97 for IBAN, Verhoeff for Aadhaar, ISO 3779 for VIN, and national weighted sums):

- If the sum **passes**, the stand-in keeps the real name: `IBAN_1`, `CREDIT_CARD_2`.
- If the sum **fails**, most types are **still hidden** with a `_LIKE` suffix (`IBAN_LIKE_1`, `CREDIT_CARD_LIKE_1`) so a mistyped IBAN does not stay on the page; strict bare-digit patterns (such as `RTN_US` or `NHS_GB`) are dropped to avoid noise. See [Check-Digit Algorithms](../id-extract/checksums.md) for the full 26-validator list and policy table.

What does **not**: emails, phones, names, and any type with no well-known extra digit. Those stay “shape only” and never get a `_LIKE` label.

You do not turn this on or off. It always runs on the regex stage. The search patterns themselves did not change.

If you pass a type list (`--anonymized-entities`) with `IBAN`, mistyped IBANs (`IBAN_LIKE`) are included. You do not have to list both.

---

## Anonymize Only Specific Entity Types

Use a text file containing the entity types you care about (one per line, uppercase).

Example filter file (`only-people-orgs.txt`):

```
PERSON
ORGANIZATION
```

Run:

```bash
pdf-anonymizer run document.pdf --anonymized-entities only-people-orgs.txt
```

Only entities whose `type` matches one of the listed values (after the hybrid Regex + LLM stage) will be replaced. Everything else stays in clear text. Listing `IBAN` also hides `IBAN_LIKE` (mistyped IBANs). You do not list the `_LIKE` name yourself unless you want only the look-alikes.

This is useful when you want to protect names and companies but leave dates, addresses, or other categories untouched.

If you also want to hide identity clues (phrases that point to one person without naming them), include `INDIRECT` on its own line. Those clues are only found when you use the **detailed** instructions (`-p best-quality` or `--prompt-name detailed`).

See the example file at `packages/pdf-anonymizer-cli/entities.example.txt`.

---

## Hide identity clues, not only names

Removing explicit names is insufficient when surrounding prose still isolates one person (for example, replacing `"Ada Lovelace"` while leaving `"the author of the first computer program in the 1840s"`).

The `detailed` prompt asks the language model to detect three common classes of indirect identifiers:

| Everyday sentence | Why it still names someone | What should be hidden |
|---|---|---|
| "a meeting with the CEO of Tesla in Austin" | Job + famous company + city | the whole clue, plus the company and city |
| "the author of the 'Harry Potter' series" | "Author of …" a unique work | the whole author phrase |
| "Acme Inc.'s only in-house patent counsel" | A one-of-a-kind role at a named company | the whole role phrase |

Use the careful profile so those instructions are actually sent:

```bash
pdf-anonymizer run interview-notes.pdf -p best-quality
```

Or keep another profile and only switch the instructions:

```bash
pdf-anonymizer run interview-notes.pdf --prompt-name detailed
```

**What you should see.** A clue may become `PERSON_1` (when the model knows the name) or `INDIRECT_1` (when it does not). Either way, the identifying words should leave the page.

**What you should not expect.** The short instructions (`simple`, used by `best-speed` and `best-cost`) do not hunt for these clues. Vague words such as "the CEO" or "a teacher in Austin" should also stay, because they could be many people.

This is a helper, not a lock. Read the result before you share it.

Conceptual background and scope limits appear in [Lecture 9: Indirect Identifiers](../101/how-different.md#2-indirect-identifiers-in-unstructured-text).

---

## Choose and Override Configuration Profiles

Profiles are the recommended way to select a quality/speed/cost tradeoff (see also the table in the [CLI Reference](cli-usage.md)).

**Quick introspection (Python)**

```python
from pdf_anonymizer_core.conf import get_config_for_profile, ConfigProfile

cfg = get_config_for_profile(ConfigProfile.BEST_QUALITY)
print(cfg.model_dump())   # see exactly what the profile resolved to
```

Any scalar override (`model_name`, `prompt_name`, `chunk_size`) takes precedence.

---

## Use the Python SDK in Pipelines / Applications

Minimal end-to-end example using the helper that mirrors the CLI:

```python
from pdf_anonymizer_core.conf import get_config_for_profile, ConfigProfile
from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.prompts import detailed
from pdf_anonymizer_core.utils import deanonymize_file, save_results

# 1. Configure like the CLI would
cfg = get_config_for_profile(ConfigProfile.BEST_SPEED)

# 2. Anonymize
anonymized_text, raw_mapping = anonymize_file(
    file_path="data/contract.pdf",
    characters_to_anonymize=cfg.chunk_size,
    prompt_template=detailed.prompt_template,
    model_name=cfg.model_name,
    chunk_overlap=cfg.chunk_overlap,
    max_retries=cfg.max_retries,
    base_retry_delay=cfg.base_retry_delay,
    max_retry_delay=cfg.max_retry_delay,
)

# 3. Persist via save_results (writes mapping atomically with mode 0600)
anonymized_path, mapping_path = save_results(
    anonymized_text,
    {v: k for k, v in raw_mapping.items()},
    "data/contract.pdf",
)

# 4. Later: restore
deanonymized_file_path, stats_file_path = deanonymize_file(
    anonymized_path,
    mapping_path,
)
print("Deanonymized file saved to:", deanonymized_file_path)
print("Stats file saved to:", stats_file_path)
```

You can also pass a custom list for `anonymized_entities` or supply your own `regex_patterns` dict for the first-stage NER.

---

## Working with Mapping Files and Deanonymization Statistics

After deanonymization the tool always writes a stats file:

`data/stats/<stem>.deanonymization_stat.json`

Example contents:

```json
{
  "anonymized_file": "...",
  "mapping_file": "...",
  "deanonymized_file": "...",
  "unused_mappings": ["PERSON_7"],
  "not_found_mappings": []
}
```

- `unused_mappings`: placeholders that existed in the map but were never present in the anonymized text (harmless).
- `not_found_mappings`: placeholders found in the anonymized text that had no entry in the map (usually indicates a corrupted or partial map).

These stats are useful for audit/compliance pipelines.

The mapping file format is `placeholder → original` (the direction used at deanonymization time). The CLI and `deanonymize_file` also accept the legacy `original → placeholder` direction and auto-detect.

---

## LLM Response Caching

The cache is off unless you pass `--cache`. A stored reply contains the chunk sent to the model and the values the model returned, so the file is a second copy of that personal data. When caching is on, the file is `data/cache/llm_responses.json`, mode `0600`, and an entry expires after 24 hours.

```bash
pdf-anonymizer run contract.pdf --cache
pdf-anonymizer purge
```

`purge` deletes `data/cache/`, `data/mappings/`, `data/stats/`, and `app.log` under the working directory. It does not delete anonymized or deanonymized documents.

```python
from pdf_anonymizer_core.llm_provider import configure_cache

configure_cache(enabled=True)
```

---

## Processing Very Large Documents

The default text path (`anonymize_file`) reads the whole file into memory, then splits it into chunks via `split_text_safe` (avoiding character-by-character splitting on long separator-free runs). In-memory CSV, Excel, and `.docx` loading (`load_table` / `load_docx`) enforces hard limits of 50 MiB on disk (plus 500,000 non-empty cells for spreadsheets and 100,000 non-empty paragraphs for Word). See [Anonymize a CSV or Excel roster](#anonymize-a-csv-or-excel-roster) and [Anonymize a Word document](#anonymize-a-word-document).

For constant-memory streaming when a known mapping is already built — or for zero-Python regex-only logs — use the Rust-backed streaming paths:

- **Streaming text replacement (SDK):** `pdf_anonymizer_core.spans.replace_entities_file(in_path, out_path, entity_texts, mapping)` streams chunk-by-chunk with an overlap lookahead window in bounded memory.
- **Streaming CSV replacement (SDK):** `pdf_anonymizer_core.tables.stream_anonymize_csv_file(source_path, dest_path, mapping, entity_texts)` streams row-by-row via the Rust `csv` crate without the 50 MiB / 500,000-cell in-memory cap.
- **Zero-Python streaming CLI:** The standalone Rust `id-extract` binary (`id-extract scan app.log --line-by-line --format jsonl` or `id-extract scrub`) scans and scrubs plain text or logs with minimal memory footprint.

A regex-only run of a synthetic 100 MB text file (one email, then filler) is the measured point via `scripts/bench_large_text.py` (PR CI runs the same harness at 20 KB to verify it executes):

- **v0.37.0 (chunker fix + Rust `id-extract` & `_native` span kernel):** completed 100 MB in **0.586 s** with **553 MiB** peak RSS (`13.377 s` / `550 MiB` RSS in pure Python after the chunker fix alone).
- **Historical baseline (27 October 2026, pre-v0.37.0):** stopped after **25 minutes and 8 seconds** with **1.86 GiB** peak RSS while still running.

On realistic prose (641 KB, 100 entities, ~30k spans), `spans.replace_entities` runs in **0.0089 s** via Rust `aho-corasick` (**0.0534 s** in pure Python), down from **12.414 s** prior to v0.37.0. Note that default `anonymize_file` still holds the full prose string in memory and is not a tested 1 GB stream; use the streaming helpers or standalone binary for multi-hundred-megabyte files.

**Practical tips**

- Start with the `best-cost` profile (larger chunks, fewer LLM calls).
- Increase `--characters-to-anonymize` further if your model has a large context window:

  ```bash
  pdf-anonymizer run huge-book.pdf -p best-cost --characters-to-anonymize 120000
  ```

- Use Markdown-aware splitting (automatic for `.pdf` and `.md`). Plain `.txt` falls back to recursive character splitting.
- Watch the log output: each chunk is logged (`Identifying entities in part X/Y...`).
- The `chunk_overlap` (profile-driven) helps the model see context across chunk boundaries for coreference.
- If you hit rate limits, the built-in retry logic with exponential backoff (and jitter) will help on transient errors. When the retries are exhausted, or the provider rejects the key, the command stops and does not write that file.

---

## HIPAA Safe Harbor coverage aid

Health notes mention more than names: visit dates, record numbers, small-area places, ages over 89.

`--entity-profile hipaa-safe-harbor` is a **coverage aid**. It:

- asks the careful prompt to look for the identifier *classes* that apply to text (the familiar list of 18 kinds: names, places smaller than a state, dates about a person, phones, emails, SSNs, record and plan numbers, licenses, vehicle and device IDs, URLs, IPs, and phrases for biometrics or face photos)
- writes dates as a **year**, ZIP codes as **first three digits**, and ages over 89 as **90+**
- does **not** hide pixels in a photo, and does **not** mean the file is legally de-identified

This is **not** a HIPAA Safe Harbor certification. A person still has to read the result. Expert Determination is a different path and is not this flag.

```bash
pdf-anonymizer run clinic-note.pdf --entity-profile hipaa-safe-harbor
```

You can still add `--operator` (your choice wins) or `--anonymized-entities` (extra types are kept, not used to shrink the list).

---

## Choose how a type is written (mask, year, hash)

By default every find becomes a stand-in such as `PERSON_1` or `CREDIT_CARD_2`. That is best for sending the page to another AI and putting names back later.

Sometimes you want a different mark:

| Operator | What the reader sees | Good for |
|---|---|---|
| `replace` | `PERSON_1` (default) | Reversible stand-ins |
| `mask` | `****-****-****-1111` | Cards, SSNs, phones (keep a little shape) |
| `generalize` | `2019`, `021**`, `40-49` | Dates, ZIP codes, ages. A shape it cannot coarsen is masked, not left as written. |
| `hash` | `H_` plus a short fingerprint | Same value always looks the same. The fingerprint is an unsalted SHA-256 prefix, so a short value such as a ZIP code can be guessed. |
| `shift` | A nearby date | Dates that must stay dates, not just a year |
| `fake` | `Jane Alvarez`, `555-0103` | Looks real; same person always gets the same fake |
| `encrypt` | `ENC1_…` (AES-256-GCM token) | Reversible with a secret; original not stored in the mapping |

```bash
pdf-anonymizer run invoice.pdf \
  --operator CREDIT_CARD=mask \
  --operator DATE=generalize \
  --operator DATE_ISO=generalize

# Invent stable fake names (same person → same fake). A secret is required.
pdf-anonymizer run notes.pdf \
  --operator PERSON=fake --operator EMAIL=fake \
  --fake-secret 'a long secret'

# Lock emails as tokens (not stored in the mapping file)
pdf-anonymizer run notes.pdf \
  --operator EMAIL=encrypt \
  --encrypt-secret 'a long secret'
```

Types you do not list stay as stand-ins. `CREDIT_CARD_LIKE` follows `CREDIT_CARD`.

`encrypt` needs `--encrypt-secret` or `ANONYMIZER_ENCRYPT_SECRET`. The same secret always yields the same token. Deanonymize with that secret. The token is longer than the original (not format-preserving). Those originals are omitted from `*.mapping.json`.

The mapping file still records how to put the original back when the written form is unique. Two dates that both become `2019` cannot both be restored uniquely.

---

## Score leftover identity clumps (linkage risk)

Hiding names is not the same as hiding *who it is*. If the masked page still says `JOB_TITLE_1 of ORGANIZATION_1 in LOCATION_1`, a reader can often put the name back.

After `run`, the tool scores those clumps (unless `--no-risk`). It **does not change the file**. It writes:

`data/stats/<stem>.risk.json`

Levels:

- **high** — job + company + place, or a nameless identity phrase (`INDIRECT_1`), or three identity clues in one passage
- **medium** — two clues together (person + city, person + company)
- **low** — only one kind of clue, or none

```bash
pdf-anonymizer run notes.pdf
pdf-anonymizer run notes.pdf --no-risk
pdf-anonymizer report data/anonymized/notes.anonymized.md
```

This is a warning light, not a proof of safety. A `low` score does not mean the page is safe to publish.

---

## Check the masked file for leftovers

Hiding names is a first pass. A leftover email or a mistyped IBAN can still sit in the masked page.

After `run`, the tool scans the result with the same cheap number/email search. It **does not rewrite** the file. It writes a report:

`data/stats/<stem>.residual_pii.json`

Stand-in labels such as `PERSON_1` or `IBAN_LIKE_1` are ignored. Real leftovers are listed.

```bash
# Default: regex scan after every run
pdf-anonymizer run notes.pdf

# Skip the scan
pdf-anonymizer run notes.pdf --no-verify

# Also ask the language model (slower)
pdf-anonymizer run notes.pdf --verify-llm

# Scan a file you already have
pdf-anonymizer verify data/anonymized/notes.anonymized.md
```

This is a helper, not a lock. Read the report (and the page) before you share.

### Hide leftovers from a residual report

To accept and mask reported leftovers using the span engine (opt-in):

```bash
# Hide every leftover listed in the report
pdf-anonymizer apply data/stats/notes.residual_pii.json --accept-all

# Or hide leftovers immediately during run
pdf-anonymizer run notes.pdf --apply-residuals
```

`--accept accept.json` selects specific strings to mask; `--skip skip.txt` leaves listed phrases visible (one phrase per line). On a TTY, `apply` without `--accept-all` or `--accept` prompts interactively. New stand-ins are appended to the mapping file. Native PDF output is not rewritten; apply the Markdown file instead. See [The apply command](cli-usage.md#the-apply-command-hide-leftovers).

---

## Limit national-ID regexes to some countries

The first, fast search knows ID shapes for 30+ countries. On a US contract that is extra noise: a Polish PESEL or an Indian Aadhaar pattern can fire on a random digit string.

`--countries` keeps **every universal pattern** (email, phone, URL, card, IBAN, IP, MAC, crypto, VIN, dates, amounts) and only the national IDs for the codes you list.

```bash
pdf-anonymizer run contract.pdf --countries US,GB
```

That still finds emails and IBANs. It still finds a US SSN and a UK National Insurance number. It does **not** run the Polish, Indian, or Chinese national-ID patterns.

Use ISO-2 codes (`US`, `GB`, `FR`, …), comma-separated, any case. Unknown codes stop the run with an error.

**SDK**

```python
from pdf_anonymizer_core.conf import filter_regex_patterns, get_config_for_profile, ConfigProfile

# Same filter the CLI uses
only_us_gb = filter_regex_patterns(["US", "GB"])

cfg = get_config_for_profile(ConfigProfile.BEST_SPEED, countries=["US", "GB"])
# cfg.regex_patterns is already filtered
```

This is a regex-stage setting only. The language model still reads the whole page and can name an ID from another country if the text is clear.

---

## Replacement is by span, not a blind search

The tool does **not** walk the page and replace every copy of the letters `May`. It finds each mention as a *span* (a start and end character), keeps the longer span when two hits overlap (`John Doe` wins over the inner `John`), and writes replacements from the end of the string so earlier offsets stay valid.

You do not turn this on. It is how replacement always works now.

There is no extra CLI flag.

---

## Score a gold fixture (TAB-style eval)

Unit tests check regexes and mappings. They do not tell you “how many real names did we miss?”. Score names are defined on [Terminology](terminology.md#how-we-measure).

`tests/eval/` is a tiny gold page plus a scorer. It reports mention-level and entity-level precision / recall / F1, split by **direct** identifiers (email, SSN, person) versus **quasi** identifiers (city, date). That split matters: a high score on cities can hide a poor score on names.

```bash
# Run the regex stage on the built-in mini fixture
uv run python scripts/eval_tab.py

# Or score your own predictions JSON
uv run python scripts/eval_tab.py --fixture tests/eval/fixture.json --predictions pred.json
```

This is tests and scripts only. It does not change `run`. It is not a legal privacy proof.

---

## Gold-corpus benchmark

Goals, sources, metrics, and CI gates are on **[Gold corpus & eval](gold-corpus.md)**. The commands are:

```bash
make gold-corpus          # download TAB / Presidio / Gretel into data/gold-corpus/
make gold-bench           # regex-only baseline (no API key)
make gold-table           # public eval table
make test-cov             # PR suite: leftover gate, residual JSON, coverage, fuzz
```

This is tests and scripts only. It is not a legal privacy proof.

---

## Advanced: Custom First-Stage Regex (SDK only)

The hybrid approach runs a fast deterministic linear-time Rust regex pass (`id-extract`) before every LLM call.
You can supply your own set (or a filtered slice of the built-in collection):

```python
from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.conf import get_config_for_profile, ConfigProfile
from pdf_anonymizer_core.prompts import detailed

# Option A: completely custom
custom_regex = {
    "EMAIL": r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
    "EMPLOYEE_ID": r"\bEMP-\d{6}\b",
    # ...
}

# Option B: built-in library, limited to some countries (plus all universal keys)
from pdf_anonymizer_core.conf import filter_regex_patterns

country_focused = filter_regex_patterns(["US", "CA", "GB", "FR", "IN", "CN", "DE"])

cfg = get_config_for_profile(ConfigProfile.BEST_SPEED)

text, mapping = anonymize_file(
    file_path="internal-log.txt",
    characters_to_anonymize=cfg.chunk_size,
    prompt_template=detailed.prompt_template,
    model_name=cfg.model_name,
    regex_patterns=country_focused,   # or custom_regex or DEFAULT_REGEX_PATTERNS
    # ... other config fields
)
```

All regex patterns run on the linear-time Rust `regex` engine (no backtracking / no ReDoS; lookarounds and backreferences are disallowed). Entity type keys (upper-cased) become the
placeholder prefixes (IBAN_3, SSN_US_2, CRYPTO_ETH_1 ...). The LLM stage still runs afterwards and
adds semantic detections the regex stage could not catch. See `conf.py` (`DEFAULT_REGEX_PATTERNS`)
and the [Identifier Atlas](../id-extract/index.md) for the full catalogue and country partitioning rules.

The default collection covers 38 countries (dedicated national, tax, driver, VAT, and business patterns) plus
18 universal patterns (credit cards, IBANs, crypto, VIN, MAC, etc.) and 31 opt-in patterns.

---

## Debugging, Logs & Observability

The CLI always configures logging to both the console (INFO level) and a file:

- `app.log` in the current working directory (or wherever the process starts)
- Real-time progress per chunk: "Identifying entities in part X/Y...", timing, regex vs LLM counts, cache hits, retry messages, etc.

When things go wrong the log is the first place to look (rate-limit errors, provider auth problems, JSON parse failures from the LLM, empty extraction, etc.).

You can also delete or move `data/cache/llm_responses.json` to force a cold run with no cached LLM responses.

---

## Run the HTTP service (or Docker)

Pipelines that sit in front of a language model often want `POST /anonymize` rather than a subprocess. Install the extra and bind to this machine:

```bash
pip install pdf-anonymizer-api
pdf-anonymizer-api --host 127.0.0.1 --port 8000
```

```bash
curl -s http://127.0.0.1:8000/anonymize \
  -H 'content-type: application/json' \
  -d '{"text":"Write to ada@example.com","use_llm":false}'
```

The response includes `entities` with `source` and `score` so you can see which detector fired. Default `use_llm` is `false` on the service (regex-only, no API key). The CLI `run` command is unchanged.

Or:

```bash
docker compose -f packages/pdf-anonymizer-api/docker-compose.yml up --build
```

Compose publishes `127.0.0.1:8000` only. There is no authentication. Full request table: [HTTP service and Docker](http-service.md).

---

## See Also

- **[HTTP service and Docker](http-service.md)** — `POST /anonymize`, compose, AppArmor.
- **[CLI Reference](cli-usage.md)** — complete flag reference, model aliases, and the profiles table.
- **[SDK & API Usage](api-usage.md)** — lower-level function signatures and returns.
- **[API Reference (auto)](api-reference.md)** — living signature documentation generated from source docstrings.
- **[Architecture Design](architecture.md)** — how chunking, consolidation, mapping, and reversal actually work.
- **[Installation & Setup](installation.md)** — provider extras and environment variables.
- **[Troubleshooting](troubleshooting.md)** — solutions to common problems encountered when following these recipes.

For conceptual background see the [Privacy & Anonymization 101](../101/index.md) track.
