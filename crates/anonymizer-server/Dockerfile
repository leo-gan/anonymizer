# Multi-stage zero-Python container image for anonymizer-server.
# Build from repository root:
#   docker build -f crates/anonymizer-server/Dockerfile -t anonymizer-server .
FROM rust:1.87-slim AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked -p anonymizer-server

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /src/target/release/anonymizer-server /usr/local/bin/anonymizer-server

EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/anonymizer-server", "--host", "0.0.0.0", "--port", "8000"]
