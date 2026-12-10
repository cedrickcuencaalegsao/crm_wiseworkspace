FROM rust:1-trixie AS chef
WORKDIR /app
ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=10

RUN rustup target add wasm32-unknown-unknown
RUN curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
# Pin dx to the same version as dioxus in frontend/Cargo.toml
RUN cargo binstall cargo-chef -y \
 && cargo binstall dioxus-cli --version 0.7.9 -y

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Pre-build the frontend's wasm dependencies
FROM chef AS build
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --target wasm32-unknown-unknown -p frontend --recipe-path recipe.json

COPY . .
WORKDIR /app/frontend
ENV XDG_DATA_HOME=/dxtools

# Note: no cache mount on /app/target here, otherwise it hides the cooked dependencies
RUN --mount=type=cache,target=/dxtools \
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