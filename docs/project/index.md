---
description: Developer documentation, CLI and Python SDK references, HTTP service, architecture, mapping encryption design, and evaluation benchmarks for pdf-anonymizer.
---

# Project Documentation

Technical reference, guides, and design notes for `pdf-anonymizer`. The repository is structured as a Python + Rust monorepo separating structured extraction, compiled Rust performance/cryptography crates, core anonymization logic, the CLI wrapper, an optional HTTP service, and two standalone zero-Python binaries.

---

## Monorepo Layout

```text
anonymizer/
├── .github/workflows/          # CI, lint, release (multi-OS abi3 wheels + binaries), and docs workflows
├── crates/                     # Rust workspace (Rust 1.87+)
│   ├── id-extract-core/        # Linear-time regex::RegexSet detector + 26 check-digit validators
│   ├── id-extract-py/          # PyO3 abi3-py310 bindings for id-extract
│   ├── anonymizer-core-rs/     # aho-corasick spans, streaming text/CSV, table_privacy, linkage risk
│   ├── anonymizer-core-py/     # PyO3 abi3-py310 bindings for pdf_anonymizer_core._native
│   ├── anonymizer-vault/       # Locked-memory (mlock + zeroize) v1/v2 mapping crypto + 0600 I/O
│   ├── id-extract-cli/         # Standalone zero-Python CLI (scan, scrub, deanonymize, vault)
│   └── anonymizer-server/      # Standalone zero-Python axum HTTP sidecar + distroless Dockerfile
├── data/                       # Local data directory for sample inputs and outputs
├── docs/                       # MkDocs documentation sources
├── packages/
│   ├── id-extract/             # Python package wrapping id-extract-py (zero runtime deps)
│   ├── pdf-anonymizer-core/    # Core SDK (loaders, recognizers, operators, crypto, eval + _native)
│   ├── pdf-anonymizer-cli/     # Typer CLI wrapper (pdf-anonymizer)
│   └── pdf-anonymizer-api/     # Optional FastAPI service (depends on core only)
├── tests/                      # Pytest suite, fuzz tests, and gold-corpus eval harness
├── Cargo.toml                  # Cargo workspace root
├── Makefile                    # Developer task targets (Python + Rust)
├── pyproject.toml              # Python workspace and dependency configuration
└── mkdocs.yml                  # Documentation site configuration
```

---

## Packages & Standalone Binaries

- **`id-extract`** — Deterministic linear-time Rust regex and checksum detector returning character offsets without modifying text (zero runtime dependencies, `cp310-abi3` wheels, plus `extract_many` batching). Ships every bundled country; filter at call time via `countries=` or `--countries`. See [id-extract](../id-extract/index.md).
- **`pdf-anonymizer-core`** — Document loaders (PDF via `pymupdf4llm` or Tesseract OCR, Markdown, plain text, `.docx`, `.csv`, `.xlsx`), hybrid detection (Rust `id-extract`, optional local GLiNER NER, multi-provider LLM router), prompt templates (`simple`, `detailed`, `hipaa`), Rust-accelerated span replacement (`aho-corasick`) and streaming text/CSV helpers, per-type operators, optional CSV/Excel $k$-anonymity (`table_privacy`), locked-memory mapping encryption (`anonymizer-vault`), residual verification, and linkage-risk reporting. Includes a transparent pure-Python fallback (`ANONYMIZER_PURE_PYTHON=1`).
- **`pdf-anonymizer-cli`** — `Typer` CLI (`run`, `deanonymize`, `verify`, `report`, `apply`, `purge`) handling `.env` loading and standard output directories.
- **`pdf-anonymizer-api`** — Optional local FastAPI service depending only on `pdf-anonymizer-core`.
- **Standalone Rust binaries (`id-extract`, `anonymizer-server`)** — Zero-Python native binaries for regex-only CLI scanning/scrubbing/vault management and high-throughput `axum` HTTP sidecar deployments. Published on [GitHub Releases](https://github.com/leo-gan/anonymizer/releases).

---

## Guide Index

### Guides
- [Installation](installation.md) — Workspace setup, PEP 508 extras, and environment variables.
- [Academic Research & IRB](academic-irb-guide.md) — 100% local workflow for qualitative transcripts, survey tables, IRB protocols, and Open Science archiving.
- [AI & RAG Pipelines](ai-rag-guide.md) — In-memory Python round-trips and local Docker sidecar integration for LLM workflows.
- [`id-extract` in Pipelines](id-extract-pipelines.md) — ReDoS-safe structured PII scanning in logs, CI gates, and Microsoft Presidio.
- [Tool Comparison](tool-comparison.md) — Neutral comparison against Textwash, ARX, Microsoft Presidio, `spaCy`, and MAT2.
- [Recipes & Workflows](recipes.md) — End-to-end CLI and SDK examples for common tasks.
- [Troubleshooting](troubleshooting.md) — Common failure modes and resolutions.

### Reference
- [CLI Reference](cli-usage.md) — Subcommands (`run`, `deanonymize`, `verify`, `report`, `apply`, `purge`), flags, profiles, and model aliases.
- [Python SDK](api-usage.md) — Programmatic entry points for text, tables, Word documents, and restoration.
- [HTTP Service & Docker](http-service.md) — Local FastAPI endpoints, Docker Compose, and AppArmor profile.
- [API Reference (auto)](api-reference.md) — Signature reference generated from source docstrings.
- [Terminology](terminology.md) — Canonical definitions for project terms and recognizer scores.

### Design & Evaluation
- [Architecture](architecture.md) — Processing pipeline, format-specific paths, and reversal internals.
- [Mapping Security](mapping-security.md) — Argon2id + AES-256-GCM envelope design, AAD binding, `0600` I/O, and memory hygiene.
- [Gold Corpus & Eval](gold-corpus.md) — Corpus sources, TAB-style metrics, and CI completeness gates.
- [Evaluation Results](eval-results.md) — Empirical leftover rates and $F_1$ scores on 6,761 public documents.
