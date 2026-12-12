FROM rust:1-trixie AS chef
WORKDIR /app

RUN rustup target add wasm32-unknown-unknown

# Official binaryen 129 (the version dx 0.7.9 expects). Cached after the first build.
ARG TARGETARCH
ARG BINARYEN_VERSION=129
RUN case "$TARGETARCH" in \
      amd64) arch=x86_64 ;; \
      arm64) arch=aarch64 ;; \
      *) echo "unsupported arch $TARGETARCH"; exit 1 ;; \
    esac; \
    curl -fL --retry 5 --retry-delay 5 --connect-timeout 30 \
      "https://github.com/WebAssembly/binaryen/releases/download/version_${BINARYEN_VERSION}/binaryen-version_${BINARYEN_VERSION}-${arch}-linux.tar.gz" \
      -o /tmp/binaryen.tgz \
 && mkdir -p /opt/binaryen \
 && tar -xzf /tmp/binaryen.tgz -C /opt/binaryen --strip-components=1 \
 && rm /tmp/binaryen.tgz \
 && /opt/binaryen/bin/wasm-opt --version

RUN curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
# Pin dx to the same version as dioxus in frontend/Cargo.toml
RUN cargo binstall cargo-chef -y \
 && cargo binstall dioxus-cli --version 0.7.9 -y

# Kept below the tool installs so tweaking these doesn't bust the layers above.
ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=3 \
    CARGO_HTTP_TIMEOUT=30

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=planner /app/recipe.json recipe.json
RUN --mount=type=cache,id=crm-wasm-target,target=/app/target \
    --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    cargo chef cook --release --target wasm32-unknown-unknown -p frontend --recipe-path recipe.json
# dx runs `cargo metadata` for the whole workspace, so fetch every crate in Cargo.lock.
RUN --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    cargo fetch

COPY . .
WORKDIR /app/frontend
ENV XDG_DATA_HOME=/dxtools \
    DX_HOME=/dxtools/dx-home \
    DX_BUNDLE_TIMEOUT_SECS=1200 \
    CARGO_NET_OFFLINE=true

RUN --mount=type=cache,id=crm-wasm-target,target=/app/target \
    --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/dxtools \
    set -eu; \
    mkdir -p /dxtools/dx-home && ln -sfn /dxtools/dx-home /root/.dx; \
    clear_locks() { \
      rm -f "${CARGO_HOME:-/usr/local/cargo}/.package-cache" 2>/dev/null || true; \
      find /dxtools /usr/local/cargo /app/target -type f \
        \( -name '.cargo-lock' -o -name '.package-cache' -o -name 'index.lock' \) \
        -delete 2>/dev/null || true; \
    }; \
    clear_locks; \
    rm -rf "$DX_HOME/tools/binaryen-129"; \
    install -d "$DX_HOME/tools"; \
    ln -sfn /opt/binaryen "$DX_HOME/tools/binaryen-129"; \
    "$DX_HOME/tools/binaryen-129/bin/wasm-opt" --version; \
    bundle_ok=0; attempt=1; max_attempts=2; \
    while [ "$attempt" -le "$max_attempts" ]; do \
      echo "==> dx bundle attempt $attempt/$max_attempts (timeout ${DX_BUNDLE_TIMEOUT_SECS}s)"; \
      set +e; \
      timeout "$DX_BUNDLE_TIMEOUT_SECS" dx bundle --platform web --release --offline; \
      status=$?; \
      set -e; \
      if [ "$status" -eq 0 ]; then bundle_ok=1; break; fi; \
      if [ "$status" -ne 124 ] || [ "$attempt" -ge "$max_attempts" ]; then \
        echo "dx bundle failed with exit $status (no further retries)"; \
        exit "$status"; \
      fi; \
      echo "dx bundle timed out; clearing locks and retrying..."; \
      clear_locks; sleep 5; \
      attempt=$((attempt + 1)); \
    done; \
    [ "$bundle_ok" = 1 ] || { echo "dx bundle did not succeed"; exit 1; }; \
    DX_PUBLIC=/app/target/dx/frontend/release/web/public; \
    if [ ! -d "$DX_PUBLIC" ]; then \
      echo "Expected bundle output missing: $DX_PUBLIC"; \
      find /app/target/dx -maxdepth 6 -type d 2>/dev/null || true; \
      exit 1; \
    fi; \
    cp -r "$DX_PUBLIC" /out

FROM nginx:stable-alpine
COPY infra/nginx/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /out /usr/share/nginx/html
EXPOSE 80