# Build from the repository root. Compose in this directory sets that context
# so this file can COPY Cargo.toml, crates/, id-extract, and pdf-anonymizer-core.
#
#   docker compose -f packages/pdf-anonymizer-api/docker-compose.yml up --build
#
# Default is regex-only: no API keys, no language-model extra.
# Compose publishes 127.0.0.1:8000. There is no authentication.
FROM rust:1.87-slim-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 python3-venv \
    && rm -rf /var/lib/apt/lists/* \
    && python3 -m venv /opt/build-venv \
    && /opt/build-venv/bin/pip install --no-cache-dir \
        "maturin>=1.7,<2.0" \
        "setuptools>=61.0" \
        wheel

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY packages/id-extract ./packages/id-extract
COPY packages/pdf-anonymizer-core ./packages/pdf-anonymizer-core
COPY packages/pdf-anonymizer-api ./packages/pdf-anonymizer-api

RUN /opt/build-venv/bin/pip wheel --no-deps --no-build-isolation --wheel-dir /wheels \
        ./packages/id-extract \
        ./packages/pdf-anonymizer-core \
        ./packages/pdf-anonymizer-api

FROM python:3.12-slim-bookworm

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    PIP_DISABLE_PIP_VERSION_CHECK=1

RUN useradd --create-home --uid 1000 anonymizer

COPY --from=builder /wheels /tmp/wheels

RUN pip install --no-cache-dir --find-links /tmp/wheels \
        /tmp/wheels/*.whl \
    && rm -rf /tmp/wheels /root/.cache/pip

USER anonymizer
WORKDIR /work
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/health')"

# 0.0.0.0 inside the container; compose publishes 127.0.0.1:8000.
CMD ["pdf-anonymizer-api", "--host", "0.0.0.0", "--port", "8000"]
