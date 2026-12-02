.PHONY: install lint format test test-cov rust-test rust-lint build-native-dev build-rust-bins gold-corpus gold-bench gold-bench-id-extract gold-table build-id-extract build-core build-cli build-api clean-id-extract clean-core clean-cli clean-api publish-core publish-cli publish-api publish-core-test publish-cli-test publish-api-test

install:
	uv pip install -e ./packages/id-extract --system
	uv pip install -e ./packages/pdf-anonymizer-core --system
	uv pip install -e ./packages/pdf-anonymizer-cli --system
	uv pip install -e ./packages/pdf-anonymizer-api --system
	uv pip install -e .[dev] --system

rust-lint:
	cargo clippy --workspace -- -D warnings

rust-test:
	cargo test -p id-extract-core -p anonymizer-core-rs -p anonymizer-vault -p id-extract-cli -p anonymizer-server

build-native-dev:
	cargo build --release -p id-extract-py -p anonymizer-core-py
	cp target/release/lib_native.so packages/id-extract/src/id_extract/_native.abi3.so
	cp target/release/libanonymizer_core_native.so packages/pdf-anonymizer-core/src/pdf_anonymizer_core/_native.abi3.so

build-rust-bins:
	cargo build --release -p id-extract-cli -p anonymizer-server

lint:
	uv run ruff check .

format:
	uv run ruff format .
	uv run ruff check . --select I --fix

test:
	uv run pytest

test-cov:
	uv run pytest --cov=id_extract --cov=pdf_anonymizer_core --cov=pdf_anonymizer_cli --cov=pdf_anonymizer_api --cov-report=term-missing --cov-report=xml:coverage.xml --cov-fail-under=$(COV_FAIL_UNDER)

# Floor set after the first measured run on this branch (77%). Do not invent 90%.
COV_FAIL_UNDER ?= 70

gold-corpus:
	uv run python scripts/download_gold_corpus.py

gold-bench:
	uv run python scripts/run_gold_benchmark.py --write-baseline

gold-bench-id-extract:
	uv run python scripts/run_id_extract_benchmark.py --write-baseline

gold-table:
	uv run python scripts/eval_public_table.py --output tests/eval/baselines/public_eval_table.md

docs-serve:
	uv run mkdocs serve

docs-build:
	uv run mkdocs build --strict

# -----------------------------
# Packaging & Publishing
# -----------------------------
ID_EXTRACT_PKG_DIR=packages/id-extract
CORE_PKG_DIR=packages/pdf-anonymizer-core
CLI_PKG_DIR=packages/pdf-anonymizer-cli
API_PKG_DIR=packages/pdf-anonymizer-api

clean-id-extract:
	rm -rf $(ID_EXTRACT_PKG_DIR)/dist $(ID_EXTRACT_PKG_DIR)/build $(ID_EXTRACT_PKG_DIR)/*.egg-info

clean-core:
	rm -rf $(CORE_PKG_DIR)/dist $(CORE_PKG_DIR)/build $(CORE_PKG_DIR)/*.egg-info

clean-cli:
	rm -rf $(CLI_PKG_DIR)/dist $(CLI_PKG_DIR)/build $(CLI_PKG_DIR)/*.egg-info

clean-api:
	rm -rf $(API_PKG_DIR)/dist $(API_PKG_DIR)/build $(API_PKG_DIR)/*.egg-info

# Build distributions (sdist+wheel)
build-id-extract: clean-id-extract
	cd $(ID_EXTRACT_PKG_DIR) && uvx --from build pyproject-build .

build-core: clean-core
	cd $(CORE_PKG_DIR) && uvx --from build pyproject-build .

build-cli: clean-cli
	cd $(CLI_PKG_DIR) && uvx --from build pyproject-build .

build-api: clean-api
	cd $(API_PKG_DIR) && uvx --from build pyproject-build .

# Publish to TestPyPI (set TWINE_USERNAME=__token__ and TWINE_PASSWORD to the TestPyPI token)
publish-core-test: build-core
	cd $(CORE_PKG_DIR) && uvx --from twine twine upload --repository testpypi dist/*

publish-cli-test: build-cli
	cd $(CLI_PKG_DIR) && uvx --from twine twine upload --repository testpypi dist/*

publish-api-test: build-api
	cd $(API_PKG_DIR) && uvx --from twine twine upload --repository testpypi dist/*

# Publish to PyPI (set TWINE_USERNAME=__token__ and TWINE_PASSWORD to the PyPI token)
publish-core: build-core
	cd $(CORE_PKG_DIR) && uvx --from twine twine upload dist/*

publish-cli: build-cli
	cd $(CLI_PKG_DIR) && uvx --from twine twine upload dist/*

publish-api: build-api
	cd $(API_PKG_DIR) && uvx --from twine twine upload dist/*