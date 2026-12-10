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
RUN cargo chef cook --release -p backend --bin api --recipe-path recipe.json

# Now build your code
COPY . .
RUN cargo build --release -p backend --bin api \
 && cp target/release/api /usr/local/bin/api

FROM debian:trixie-slim
RUN useradd --system --uid 10001 app
COPY --from=build /usr/local/bin/api /usr/local/bin/api
USER app
EXPOSE 3000
CMD ["api"]