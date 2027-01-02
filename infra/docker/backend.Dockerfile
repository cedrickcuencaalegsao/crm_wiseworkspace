FROM rust:1-trixie AS chef
WORKDIR /app
ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=10
RUN cargo install cargo-chef --locked

# Work out the dependency list from Cargo.toml / Cargo.lock
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Build only dependencies (this layer stays cached until Cargo.lock changes)
FROM chef AS build
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release -p backend --bin api --bin migrate --bin seed --bin worker --recipe-path recipe.json

# Now build your code
COPY . .
RUN cargo build --release -p backend --bin api --bin migrate --bin seed --bin worker \
 && cp target/release/api target/release/migrate target/release/seed target/release/worker /usr/local/bin/

FROM debian:trixie-slim
RUN useradd --system --uid 10001 --create-home app \
 && apt-get update \
 && apt-get install -y --no-install-recommends util-linux curl ca-certificates postgresql-client \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /usr/local/bin/api /usr/local/bin/api
COPY --from=build /usr/local/bin/migrate /usr/local/bin/migrate
COPY --from=build /usr/local/bin/seed /usr/local/bin/seed
COPY --from=build /usr/local/bin/worker /usr/local/bin/worker
COPY infra/docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 755 /usr/local/bin/entrypoint.sh
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
EXPOSE 3000
CMD ["api"]
