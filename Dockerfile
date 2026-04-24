FROM rust:1-slim-trixie AS builder
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:trixie-slim AS runtime
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
RUN useradd -r -u 1001 -s /usr/sbin/nologin app
WORKDIR /app
COPY --from=builder /app/target/release/soliloquio .
RUN chown app:app /app/soliloquio
USER app
CMD ["./soliloquio"]
