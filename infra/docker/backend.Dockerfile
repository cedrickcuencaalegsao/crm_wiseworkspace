FROM rust:1-trixie AS build
WORKDIR /app

ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=10

COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release -p backend --bin api \
 && cp target/release/api /usr/local/bin/api

FROM debian:trixie-slim
RUN useradd --system --uid 10001 app
COPY --from=build /usr/local/bin/api /usr/local/bin/api
USER app
EXPOSE 3000
CMD ["api"]