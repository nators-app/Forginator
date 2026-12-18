# Multi-stage Pure Rust Container Build for AWS (App Runner / Lightsail / ECS -> forgi.nators.app)
FROM rust:1.85-bookworm AS builder
WORKDIR /build

RUN rustup target add wasm32-unknown-unknown

COPY Cargo.toml ./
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
EXPOSE 3000

CMD ["forginator"]
