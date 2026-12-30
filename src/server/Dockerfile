FROM rust:1.85-bookworm AS builder
WORKDIR /app
COPY src/protocol ./src/protocol
COPY src/server ./src/server
WORKDIR /app/src/server
RUN cargo build --release --bin stannum-api --bin stannum-worker

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates iproute2 iptables && rm -rf /var/lib/apt/lists/*
WORKDIR /opt/stannum
COPY --from=builder /app/src/server/target/release/stannum-api /usr/local/bin/stannum-api
COPY --from=builder /app/src/server/target/release/stannum-worker /usr/local/bin/stannum-worker
COPY src/server/config ./config
EXPOSE 443/tcp 443/udp
CMD ["stannum-api", "--env", "production"]
