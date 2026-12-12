FROM rust:1-trixie AS chef
WORKDIR /app
# Fail network stalls quickly instead of spinning for ~50 minutes.
ENV CARGO_HTTP_MULTIPLEXING=false \
    CARGO_NET_RETRY=3 \
    CARGO_HTTP_TIMEOUT=30

RUN rustup target add wasm32-unknown-unknown
RUN curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
# Pin dx to the same version as dioxus in frontend/Cargo.toml
RUN cargo binstall cargo-chef -y \
 && cargo binstall dioxus-cli --version 0.7.9 -y

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Pre-build the frontend's wasm dependencies into shared BuildKit caches so
# `dx bundle` can reuse them (cache mounts are not stored in image layers).
FROM chef AS build
COPY --from=planner /app/recipe.json recipe.json
RUN --mount=type=cache,id=crm-wasm-target,target=/app/target \
    --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    cargo chef cook --release --target wasm32-unknown-unknown -p frontend --recipe-path recipe.json
# dx runs `cargo metadata` for the whole workspace on all platforms, so every
# crate in Cargo.lock must be in the registry, not only the frontend's wasm deps.
RUN --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    cargo fetch

COPY . .
WORKDIR /app/frontend
ENV XDG_DATA_HOME=/dxtools \
    # Hard cap so a stuck cargo lock/network wait cannot hang the image build.
    DX_BUNDLE_TIMEOUT_SECS=1200

# Capture dx exit status outside `if`; after a failed `if cmd; then…; fi`, $? is 0.
# Retry once only on timeout (124) or lock-ish failures; fail fast on compile errors.
RUN --mount=type=cache,id=crm-wasm-target,target=/app/target \
    --mount=type=cache,id=crm-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/dxtools \
    set -eu; \
    mkdir -p /dxtools/dx-home && ln -sfn /dxtools/dx-home /root/.dx; \
    # Drop stale locks left by interrupted BuildKit cache mounts / prior dx runs.
    rm -f "${CARGO_HOME:-/usr/local/cargo}/.package-cache" \
          "${CARGO_HOME:-/usr/local/cargo}/registry/cache/.cargo-lock" \
          /root/.dx/.cargo-lock 2>/dev/null || true; \
    find /dxtools -type f \( -name '*.lock' -o -name '.cargo-lock' -o -name 'index.lock' \) -delete 2>/dev/null || true; \
    bundle_ok=0; \
    attempt=1; \
    max_attempts=2; \
    while [ "$attempt" -le "$max_attempts" ]; do \
      echo "==> dx bundle attempt $attempt/$max_attempts (timeout ${DX_BUNDLE_TIMEOUT_SECS}s)"; \
      set +e; \
      timeout "$DX_BUNDLE_TIMEOUT_SECS" dx bundle --platform web --release; \
      status=$?; \
      set -e; \
      if [ "$status" -eq 0 ]; then \
        bundle_ok=1; \
        break; \
      fi; \
      retryable=0; \
      if [ "$status" -eq 124 ]; then \
        echo "dx bundle timed out after ${DX_BUNDLE_TIMEOUT_SECS}s (attempt $attempt)"; \
        retryable=1; \
      else \
        echo "dx bundle failed with exit $status (attempt $attempt)"; \
        # Heuristic: cargo/dx lock stalls often leave lock files behind.
        if find /dxtools /usr/local/cargo /app/target -type f \( -name '*.lock' -o -name '.cargo-lock' -o -name 'index.lock' \) 2>/dev/null | grep -q .; then \
          echo "Detected stale lock files; treating as retryable"; \
          retryable=1; \
        fi; \
      fi; \
      if [ "$retryable" != 1 ] || [ "$attempt" -ge "$max_attempts" ]; then \
        echo "dx bundle failed (no further retries)"; \
        exit "$status"; \
      fi; \
      echo "Clearing stale locks and retrying..."; \
      rm -f "${CARGO_HOME:-/usr/local/cargo}/.package-cache" 2>/dev/null || true; \
      find /dxtools /usr/local/cargo /app/target -type f \( -name '*.lock' -o -name '.cargo-lock' -o -name 'index.lock' \) -delete 2>/dev/null || true; \
      sleep 5; \
      attempt=$((attempt + 1)); \
    done; \
    if [ "$bundle_ok" != 1 ]; then \
      echo "dx bundle did not succeed"; \
      exit 1; \
    fi; \
    DX_PUBLIC=/app/target/dx/frontend/release/web/public; \
    if [ ! -d "$DX_PUBLIC" ]; then \
      echo "Expected bundle output missing: $DX_PUBLIC"; \
      find /app/target/dx -maxdepth 6 -type d 2>/dev/null || true; \
      exit 1; \
    fi; \
    # Copy out of the cache mount into a real layer path for the nginx stage.
    cp -r "$DX_PUBLIC" /out

FROM nginx:stable-alpine
COPY infra/nginx/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /out /usr/share/nginx/html
EXPOSE 80
