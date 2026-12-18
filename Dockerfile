# Multi-stage Pure Rust Container Build for Closed Spec Vault (AWS / VPS / Local -> forgi.nators.app)
FROM rust:1.85-bookworm AS builder
WORKDIR /build

RUN rustup target add wasm32-unknown-unknown

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release -p spec-wasm --target wasm32-unknown-unknown \
 && cargo build --release -p spec-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -u 10001 forgi

WORKDIR /app
COPY --from=builder /build/target/release/forginator /usr/local/bin/forginator
RUN mkdir -p /app/data && chown -R forgi:forgi /app

USER forgi
ENV PORT=3000
ENV DATA_DIR=/app/data
ENV ALLOW_SIGNUP=false
EXPOSE 3000

CMD ["forginator"]
