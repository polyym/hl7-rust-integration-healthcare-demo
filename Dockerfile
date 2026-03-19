# Build stage
FROM rust:1.85-slim AS builder
# reqwest depends on OpenSSL — install the build-time dependencies
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/receiver /usr/local/bin/receiver
COPY --from=builder /app/target/release/sender /usr/local/bin/sender
EXPOSE 2575 8080
CMD ["receiver"]
