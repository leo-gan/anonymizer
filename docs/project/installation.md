# Installation & Setup

This guide details how to set up PDF Anonymizer for development or programmatic usage.

---

## Development Installation (Monorepo)

The repository uses **`uv`** for Python dependencies and **Cargo (Rust 1.87+)** for the native Rust crates under `crates/`. Install [`uv`](https://astral.sh/docs/uv#installation) and [Rust (`rustup`)](https://rustup.rs/) if you plan to build from source. End-user `pip install` downloads prebuilt `cp310-abi3` wheels and does **not** require a Rust compiler.

### Steps
1.  **Clone the repository**:
    ```bash
    git clone https://github.com/leo-gan/anonymizer.git
    cd anonymizer
    ```

2.  **Sync the workspace**:
    Run `uv sync` to create a virtual environment and install all development tools alongside workspace members:
    ```bash
    uv sync --group dev
    ```
    This sync command installs `id-extract`, `pdf-anonymizer-core`, `pdf-anonymizer-cli`, `pdf-anonymizer-api`, the Excel extra (`openpyxl`), the Word extra (`python-docx`), and the dependencies for all supported LLM providers (`google`, `ollama`, `huggingface`, `openrouter`, `openai`, `anthropic`).

3.  **Rebuild native Rust extensions after editing `crates/`**:
    ```bash
    make build-native-dev
    ```

4.  **Activate the virtual environment**:
    ```bash
    source .venv/bin/activate
    ```

---

## Installing as a Library Dependency

If you are using `id-extract`, `pdf-anonymizer-core`, or `pdf-anonymizer-cli` in a separate external project, you can install them via `pip` or `uv`. Prebuilt `cp310-abi3` wheels for `id-extract` and `pdf-anonymizer-core` cover Linux (`x86_64`, `aarch64` manylinux), macOS (`arm64`, `x86_64`), and Windows (`amd64`) on Python 3.10+.

`id-extract` is the linear-time Rust regex and checksum detector with **zero runtime dependencies**. It returns placements and does not replace text. `pip install id-extract` ships every bundled country. Narrow the set at call time with `extract(..., countries=["CA", "FR", "GB"])` or the CLI `--countries` flag. Standalone guide: [id-extract](../id-extract/index.md).

```bash
pip install id-extract
```

To keep the installation footprint small, the core package uses **PEP 508 Extras** for specific LLM providers. Install only the providers you plan to use:

```bash
# Base package only (no provider dependencies; CSV works here)
pip install pdf-anonymizer-core

# Install specific provider support
pip install "pdf-anonymizer-core[google]"
pip install "pdf-anonymizer-core[ollama]"
pip install "pdf-anonymizer-core[openai,anthropic]"

# Excel (.xlsx) input
pip install "pdf-anonymizer-core[excel]"

# Word (.docx) input
pip install "pdf-anonymizer-core[docx]"

# Local HTTP service (separate package; depends on core only)
pip install pdf-anonymizer-api
```

### Available Extras
*   `[google]`: Installs the Google GenAI SDK (`google-genai`).
*   `[ollama]`: Installs the Ollama integration library.
*   `[huggingface]`: Installs libraries to connect to Hugging Face Hub models.
*   `[openrouter]`: Installs client tools to query OpenRouter.
*   `[openai]`: Installs the official OpenAI API SDK.
*   `[anthropic]`: Installs the official Anthropic API SDK.
*   `[excel]`: Installs `openpyxl` for `.xlsx` input. CSV uses the stdlib and needs no extra.
*   `[docx]`: Installs `python-docx` for `.docx` input. Legacy `.doc` and macro-enabled `.docm` are rejected.
*   `[ner]`: Installs `gliner` for local span NER (names and organizations). Pulls PyTorch. Off until you install it; `best-speed` then skips the cloud language model.
*   HTTP service is a **separate package**, `pdf-anonymizer-api`. It depends on core only, not the CLI. See [HTTP service and Docker](http-service.md).

Scanned PDFs need the **Tesseract** binary on `PATH` and the `--ocr` flag. That is a system package, not a pip extra. See [OCR a scanned PDF](recipes.md#ocr-a-scanned-pdf).

---

## Standalone Zero-Python Binaries

For regex-only workflows without Python, download `id-extract` (CLI scanner/scrubber/vault) or `anonymizer-server` (`axum` HTTP sidecar) from [GitHub Releases](https://github.com/leo-gan/anonymizer/releases) (Linux `x86_64`/`aarch64`, macOS `aarch64`, Windows `x86_64`), and verify downloads against `SHA256SUMS` or GitHub provenance attestations:

```bash
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify id-extract-x86_64-unknown-linux-gnu --repo leo-gan/anonymizer
```

Or build both binaries locally with Rust 1.87+:

```bash
make build-rust-bins
```

---

## Environment Variables Configuration

To run the anonymizer with cloud providers, you must supply API credentials. The CLI automatically loads a `.env` file from the directory where the command is executed or any parent directory. 

Create a `.env` file at the root of the repository:

```env
# Google GenAI (Gemini Models)
GOOGLE_API_KEY="AIzaSy..."

# OpenAI
OPENAI_API_KEY="sk-proj-..."

# Anthropic (Claude Models)
ANTHROPIC_API_KEY="sk-ant-..."

# Hugging Face Hub
HUGGING_FACE_TOKEN="hf_..."

# OpenRouter
OPENROUTER_API_KEY="sk-or-v1-..."

# Ollama Local Host (Optional, defaults to localhost:11434)
OLLAMA_HOST="http://localhost:11434"

# Optional: lock mapping files as *.mapping.json.enc (AES-256-GCM + Argon2id)
ANONYMIZER_MAPPING_KEY="a long secret"

# Optional: seed for --operator TYPE=fake (same person → same fake)
ANONYMIZER_FAKE_SECRET="another long secret"

# Optional: secret for --operator TYPE=encrypt (ENC1_... AES-256-GCM tokens)
ANONYMIZER_ENCRYPT_SECRET="another long secret"

# Optional: bypass compiled Rust _native kernels in pdf-anonymizer-core (debugging/fallback)
# ANONYMIZER_PURE_PYTHON="1"
```

`ANONYMIZER_MAPPING_KEY` is optional. Without it, maps stay plaintext JSON. `ANONYMIZER_FAKE_SECRET` is required when an operator is `fake`, and `ANONYMIZER_ENCRYPT_SECRET` when an operator is `encrypt`. There are no built-in secrets.

---

## Verifying the Setup

To verify that the installation succeeded and all Python and Rust tests pass, run:

```bash
uv run pytest
make rust-test
```

If the tests pass, you are ready to use the CLI tool!

---

## See Also

- **[Recipes & Common Workflows](recipes.md)** — practical examples that build on the setup described here (profiles, local models, caching, etc.).
- **[CLI Reference](cli-usage.md)** — command options and configuration profiles.
- **[SDK & API Usage](api-usage.md)** — using the library programmatically.
- **[Architecture Design](architecture.md)** — internals that rely on the environment you set up.
- **[API Reference (auto)](api-reference.md)** — detailed API surface.
