FROM rust:1-trixie AS build
WORKDIR /app

ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=10

RUN rustup target add wasm32-unknown-unknown
RUN curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
RUN cargo binstall dioxus-cli --version '^0.7' -y
COPY . .

# Download crates first. If the network is the problem, it fails HERE with cargo's own message.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo fetch --locked

WORKDIR /app/frontend

# dx downloads wasm-bindgen, esbuild, tailwind and wasm-opt on first use.
# Keep them in a cache so a failed or repeated build doesn't download them again.
ENV XDG_DATA_HOME=/dxtools

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    --mount=type=cache,target=/dxtools \
    mkdir -p /dxtools/dx-home && ln -sfn /dxtools/dx-home /root/.dx; \
    for i in 1 2 3; do \
      dx bundle --platform web --release && break; \
      if [ "$i" = 3 ]; then exit 1; fi; \
      echo "dx bundle failed (attempt $i), retrying..."; sleep 5; \
    done; \
    cp -r /app/target/dx/frontend/release/web/public /out

FROM nginx:stable-alpine
COPY infra/nginx/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /out /usr/share/nginx/html
EXPOSE 80
