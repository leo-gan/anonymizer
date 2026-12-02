# Contributing to PDF Anonymizer

Thank you for your interest in contributing! This document explains how to set up your environment and run the most common development tasks.

## Development Environment

This project uses [`uv`](https://docs.astral.sh/uv/) for Python dependency management and Cargo (Rust 1.87+) for native crates. It is organized as a monorepo with four Python packages under `packages/` and a seven-crate Rust workspace under `crates/`.

```bash
# 1. Install uv (https://astral.sh/docs/uv#installation) and Rust 1.87+ (https://rustup.rs/)
# 2. Clone and sync the full dev environment (includes all LLM provider extras + docs tools)
git clone https://github.com/leo-gan/anonymizer.git
cd anonymizer
uv sync --group dev

# 3. Build native Rust extensions into the editable Python packages (when modifying crates/)
make build-native-dev

# Activate the virtualenv created by uv (optional but convenient)
source .venv/bin/activate   # or `.venv\Scripts\activate` on Windows
```

The dev group installs:
- `id-extract`, `pdf-anonymizer-core`, `pdf-anonymizer-cli`, and `pdf-anonymizer-api` in editable mode
- All provider extras (google, ollama, openai, anthropic, huggingface, openrouter)
- Testing, linting, and MkDocs tooling

Create a `.env` file in the project root (or inside `packages/pdf-anonymizer-cli`) with any API keys you plan to use for testing.

## Common Tasks

Use the `Makefile` for convenience (or run the underlying `uv run` / `cargo` commands directly).

| Task                    | Command                              | Notes |
|-------------------------|--------------------------------------|-------|
| Lint (Python)           | `make lint` or `uv run ruff check .` |       |
| Format (Python)         | `make format`                        | Also fixes imports |
| Run Python tests        | `make test` or `uv run pytest`       | Set `ANONYMIZER_PURE_PYTHON=1` to test the pure-Python fallback |
| Lint (Rust)             | `make rust-lint`                     | `cargo clippy --workspace -- -D warnings` |
| Run Rust tests          | `make rust-test`                     | Tests all Rust library and binary crates |
| Rebuild native `.so`    | `make build-native-dev`              | Builds `id-extract-py` and `anonymizer-core-py` in release mode |
| Build standalone binaries | `make build-rust-bins`             | Builds `id-extract` and `anonymizer-server` in `target/release/` |
| Serve docs locally      | `make docs-serve` or `uv run mkdocs serve` | Live-reloads while you edit `docs/` |
| Build docs              | `make docs-build` or `uv run mkdocs build --strict` | Produces `site/` (ignored by git) |
| Build distribution packages | `make build-id-extract` / `make build-core` / `make build-cli` / `make build-api` | Uses `uvx --from build ...` (`maturin` for native packages) |
| Clean build artifacts   | `make clean-id-extract` / `make clean-core` / `make clean-cli` / `make clean-api` |       |
| Publish to PyPI         | GitHub Release `vX.Y.Z`              | See [Releasing](#releasing) |

### Running the CLI during development

```bash
uv run pdf-anonymizer --help
uv run pdf-anonymizer run data/sample.pdf --config-profile best-speed
uv run pdf-anonymizer deanonymize ...
```

### Running the SDK from Python

```bash
uv run python -c "
from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.prompts import detailed
print(anonymize_file('data/sample.pdf', 50000, detailed.prompt_template, 'gemini-2.5-flash'))
"
```

## Documentation

- Source lives in `docs/`.
- The site is built with MkDocs + Material.
- New practical examples go in `docs/project/recipes.md`.
- Product words (leftover, gold corpus, quasi-identifier) go in `docs/project/terminology.md`. Do not invent a second definition on another page.
- New CLI flags also belong on the [CLI History](docs/project/cli-usage.md#history) list.
- Privacy-metric experiments go in `tests/eval/`. Goals and workflows: [Gold corpus & eval](docs/project/gold-corpus.md). Completeness gates and fuzz live in `tests/eval/test_completeness.py` and `tests/test_fuzz.py`.
- Hand-written usage guidance lives in `docs/project/`.
- Auto-generated reference (via mkdocstrings) is at `docs/project/api-reference.md`.
- Please keep docstrings in the Python source reasonably complete — they feed the API reference.

After editing docs you can preview with `uv run mkdocs serve`.

## Releasing

Versions of `pdf-anonymizer-core`, `pdf-anonymizer-cli`, `pdf-anonymizer-api`, the workspace root, `CITATION.cff`, and the `anonymizer-*` Rust crates stay aligned. `packages/id-extract` (and `crates/id-extract-*`) maintain their own semver line (`0.1.0` and up).

1. Land the version bump on `main`.
2. Create a GitHub Release tagged `vX.Y.Z` on `leo-gan/anonymizer` (categories come from `.github/release.yml`).
3. The [Release](.github/workflows/release.yml) workflow builds multi-platform PyO3 `cp310-abi3` wheels and sdists for `id-extract` and `pdf-anonymizer-core` via `PyO3/maturin-action`, pure-Python wheels and sdists for `pdf-anonymizer-cli` and `pdf-anonymizer-api`, and standalone Rust binaries (`id-extract`, `anonymizer-server`) for Linux (`x86_64`, `aarch64`), macOS (`aarch64`), and Windows (`x86_64`), attaches all artifacts with `SHA256SUMS` and GitHub build provenance attestations, and publishes Python distributions to PyPI.

PyPI upload uses Trusted Publishing (OIDC), not a stored token. Each of `id-extract`, `pdf-anonymizer-core`, `pdf-anonymizer-cli`, and `pdf-anonymizer-api` needs a GitHub trusted publisher: owner `leo-gan`, repository `anonymizer`, workflow `release.yml`, environment `pypi`.

## Pull Requests

1. Create a feature branch.
2. Make sure `uv run ruff check .`, `uv run pytest`, `make rust-lint`, and `make rust-test` pass (run `cargo fmt --check` when editing Rust).
3. If you touched docs, run `uv run mkdocs build --strict` locally.
4. Open a PR. CI will run Python and Rust lint + test suites automatically.

## Questions?

Open an issue or discussion on GitHub. We're happy to help you get set up or discuss design ideas before you write code.

Thanks for contributing!
