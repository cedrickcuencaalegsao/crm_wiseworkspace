COMPOSE := docker compose -f infra/docker-compose.yaml -f infra/docker-compose.tunnel.yaml

# ---------- Cloudflare tunnel ----------
# Named tunnel if [cloudflare] tunnel_token is set in config.toml, otherwise a free quick tunnel (random trycloudflare.com URL)
TUNNEL_TOKEN   := $(shell awk '/^\[/{s=($$0=="[cloudflare]");next} s && $$1=="tunnel_token"{sub(/^[^=]*=[ \t]*"/,"");sub(/".*$$/,"");print;exit}' config.toml 2>/dev/null)
TUNNEL_PROFILE := $(if $(TUNNEL_TOKEN),named,quick)
ALL_PROFILES   := --profile quick --profile named

.DEFAULT_GOAL := help
.PHONY: help check-config run docker-rebuild down logs ps tunnel-url

help:
	@echo "make run                 - full Docker stack + Cloudflare tunnel (WASM rebuild on frontend changes)"
	@echo "make docker-rebuild      - stop, rebuild from scratch with no cache, start (slow)"
	@echo "make down                - stop containers (keeps images and build cache)"
	@echo "make logs                - follow logs from all services"
	@echo "make ps                  - show container status"
	@echo "make tunnel-url          - show the public tunnel URL"
	@echo "make run-local           - fast UI loop: API + dx serve on Mac, DB/Redis in Docker"
	@echo "make local-down          - stop the local DB/Redis containers"
	@echo "make add-icon <name...>  - download Lucide icons, e.g. make add-icon eye eye-off"

check-config:
	@test -f config.toml || (echo "config.toml is missing. Run: cp config.example.toml config.toml" && exit 1)

run: check-config
	$(COMPOSE) --profile $(TUNNEL_PROFILE) up --build -d --remove-orphans
	@echo "Running at http://localhost:8080"
	@$(MAKE) --no-print-directory tunnel-url

docker-rebuild: check-config
	$(COMPOSE) $(ALL_PROFILES) down
	$(COMPOSE) --profile $(TUNNEL_PROFILE) build --no-cache
	$(COMPOSE) --profile $(TUNNEL_PROFILE) up -d --remove-orphans
	@echo "Running at http://localhost:8080"
	@$(MAKE) --no-print-directory tunnel-url

tunnel-url:
ifeq ($(TUNNEL_PROFILE),quick)
	@for i in $$(seq 1 30); do \
	    url=$$($(COMPOSE) --profile quick logs tunnel-quick 2>/dev/null | grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' | tail -1); \
	    if [ -n "$$url" ]; then echo "Public at $$url"; exit 0; fi; sleep 1; \
	done; echo "Tunnel URL not ready yet, run: make tunnel-url"
else
	@echo "Public at your Cloudflare named tunnel hostname"
endif

# Stop containers only. Keep images and BuildKit cache (including the /dxtools
# mount) so the next `make run` reuses cargo-chef layers and dx's downloaded tools.
# Use `make docker-rebuild` for a from-scratch build.
down:
	$(COMPOSE) $(ALL_PROFILES) down --remove-orphans

logs:
	$(COMPOSE) $(ALL_PROFILES) logs -f

ps:
	$(COMPOSE) $(ALL_PROFILES) ps

# ---------- local (no Docker for api/frontend, no tunnel) ----------
LOCAL_COMPOSE = CONFIG_FILE=../config.local.toml docker compose -p crm-local -f infra/docker-compose.yaml -f infra/docker-compose.local.yaml

# Use Dioxus's dx, not Homebrew Deno's dx
DX ?= $(HOME)/.cargo/bin/dx

.PHONY: local-config local-infra api-local web-local run-local local-down

local-config:
	@test -f config.toml || (echo "config.toml is missing" && exit 1)
	@test -f config.local.toml || (sed -e 's/^host = "postgres"/host = "localhost"/' -e 's/^host = "redis"/host = "localhost"/' -e 's/^port = 5432/port = 5433/' -e 's/^port = 6379/port = 6380/' config.toml > config.local.toml && echo "Created config.local.toml")

local-infra: local-config
	$(LOCAL_COMPOSE) up -d --wait postgres redis

api-local: local-config
	APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api

web-local:
	cd frontend && $(DX) serve --platform web --port 8081

run-local: local-infra
	@echo "API: http://localhost:3000  |  App: http://localhost:8081  |  Ctrl+C stops both"
	@trap 'kill 0' INT TERM EXIT; \
	    APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api & \
	    (cd frontend && $(DX) serve --platform web --port 8081) & \
	    wait

local-down:
	$(LOCAL_COMPOSE) down

# ---------- icons (Lucide) ----------
ICONS_DIR  := frontend/assets/icons
ICONS_RS   := frontend/src/components/icons/mod.rs
LUCIDE_URL := https://cdn.jsdelivr.net/npm/lucide-static@1/icons

# Lets you write `make add-icon eye eye-off` instead of `make add-icon name=eye`
ifeq (add-icon,$(firstword $(MAKECMDGOALS)))
  ICON_NAMES := $(wordlist 2,$(words $(MAKECMDGOALS)),$(MAKECMDGOALS))
  ifneq ($(ICON_NAMES),)
    $(eval $(ICON_NAMES):;@:)
  endif
endif

.PHONY: add-icon
add-icon:
	@test -n "$(ICON_NAMES)" || (echo "Usage: make add-icon <icon-name> [more...]   (names from https://lucide.dev/icons)" && exit 1)
	@test -f $(ICONS_RS) || (echo "$(ICONS_RS) is missing, create it first" && exit 1)
	@mkdir -p $(ICONS_DIR)
	@for n in $(ICON_NAMES); do \
	    file="$(ICONS_DIR)/$$n.svg"; \
	    if ! curl -fsSL "$(LUCIDE_URL)/$$n.svg" -o "$$file"; then \
	        rm -f "$$file"; echo "✗ No Lucide icon named '$$n'"; exit 1; \
	    fi; \
	    const=$$(echo "$$n" | tr 'a-z-' 'A-Z_'); \
	    if grep -q "pub const $$const:" $(ICONS_RS); then \
	        echo "↻ Updated $$file (already registered as icons::$$const)"; \
	    else \
	        [ -z "$$(tail -c1 $(ICONS_RS))" ] || echo >> $(ICONS_RS); \
	        echo "pub const $$const: &str = include_str!(\"../../../assets/icons/$$n.svg\");" >> $(ICONS_RS); \
	        echo "✓ Added $$file  →  icons::$$const"; \
	    fi; \
	done