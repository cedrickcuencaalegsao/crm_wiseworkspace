# Resolve config.toml when the recipe runs, not when the Makefile is parsed.
# Docker mounts that path as the app_config secret. A symlink (make init, or
# deploy.yml -> ~/crm/config.toml) is often unreadable to the daemon on /mnt/c,
# which leaves the secret empty and Postgres/Redis unhealthy.
COMPOSE = CONFIG_FILE="$$(readlink -f "$(CURDIR)/config.toml")" docker compose -f infra/docker-compose.yaml -f infra/docker-compose.tunnel.yaml

API_IMAGE ?= crm-api:dev
WEB_IMAGE ?= crm-web:dev

# ---------- Cloudflare tunnel ----------
# Named tunnel if [cloudflare] tunnel_token is set in config.toml, otherwise a free quick tunnel (random trycloudflare.com URL).
# Strips Windows \r and ignores the example placeholder, so a fresh or Windows-edited config.toml still picks the right tunnel.
TUNNEL_TOKEN   := $(shell awk '{sub(/\r$$/,"")} /^\[/{s=($$0=="[cloudflare]");next} s && $$1=="tunnel_token"{sub(/^[^=]*=[ \t]*"/,"");sub(/".*$$/,"");print;exit}' config.toml 2>/dev/null)
TUNNEL_TOKEN   := $(filter-out paste-your-tunnel-token-here,$(TUNNEL_TOKEN))
TUNNEL_PROFILE := $(if $(TUNNEL_TOKEN),named,quick)
ALL_PROFILES   := --profile quick --profile named

# ---------- terminal colors ----------
# Warnings yellow, success green, errors red, normal text gray.
# Piped or redirected output stays plain. NO_COLOR=1 also disables colors.
help init check-app-key config-init check-config deploy docker-rebuild docker-rebuild-app \
docker-rebuild-infra worker-restart run docker-migrate docker-migrate-refresh docker-seed seed-admin tunnel-url \
tunnel-restart down logs ps docker-clean docker-clean-all clean migrate \
migrate-refresh seed local-config local-infra api-local web-local run-local local-down \
add-icon : SHELL = $(CURDIR)/infra/scripts/make-color.sh

# Show the commands Make normally echoes, in gray on a terminal.
# Dry runs keep Make's original display.
CRM_SHORT_FLAGS := $(firstword $(MAKEFLAGS))
ifneq ($(filter -%,$(CRM_SHORT_FLAGS)),)
CRM_SHORT_FLAGS :=
endif
CRM_TRACE := @: __CRM_MAKE_TRACE__;
ifneq ($(findstring s,$(CRM_SHORT_FLAGS)),)
CRM_TRACE := @
endif
ifneq ($(findstring n,$(CRM_SHORT_FLAGS)),)
CRM_TRACE :=
endif

.DEFAULT_GOAL := help
.PHONY: help init deploy config-init check-config run docker-rebuild docker-rebuild-app docker-rebuild-infra worker-restart docker-migrate docker-migrate-refresh docker-seed down logs ps tunnel-url tunnel-restart docker-clean docker-clean-all clean

help:
	@echo "make init                - server setup: link config.toml, generate AppKey and passwords, initialize and run infra/deploy.sh"
	@echo "make deploy              - safe deploy via infra/deploy.sh (keeps nginx up with 503 maintenance page)"
	@echo "make docker-rebuild      - rebuild and restart only the app (api1, api2, web, worker) --no-cache; run make init first"
	@echo "make docker-rebuild-app  - fast cached rebuild of app code only (api1, api2, web, worker); run make init first"
	@echo "make docker-rebuild-infra - apply nginx/compose changes (recreates nginx, repairs stale config mounts, no app build)"
	@echo "make worker-restart      - recreate only the mail worker after editing [mail] in config.toml (zero downtime)"
	@echo "make run                 - raw rebuild changed images and start, with tunnel (bypasses maintenance deploy)"
	@echo "make down                - stop and remove the containers (tunnel included)"
	@echo "make logs                - follow logs from all services"
	@echo "make ps                  - show container status"
	@echo "make tunnel-url          - show the public tunnel URL"
	@echo "make tunnel-restart      - recreate the Cloudflare tunnel container and print the new URL"
	@echo "make docker-migrate      - apply SQL migrations to the Docker (make run) database"
	@echo "make docker-migrate-refresh - drop the Docker database schema and re-apply all migrations (DESTRUCTIVE)"
	@echo "make docker-seed         - migrate, then wipe and reload dev data in the Docker database"
	@echo "make seed-admin          - server: migrate and create one admin account, without demo data (keeps existing data)"
	@echo "make check-config        - create/repair config.toml, fill missing secrets, check required values"
	@echo "make check-app-key       - read-only check that [app] AppKey is set (never prints it)"
	@echo "make docker-clean        - stop containers and delete the CRM images (keeps DB data)"
	@echo "make docker-clean-all    - same, plus delete DB/Redis/tunnel volumes (DESTRUCTIVE)"
	@echo "make clean               - delete the Rust target/ folder"
	@echo "make run-local           - API + frontend on your Mac, DB/Redis in Docker"
	@echo "make local-down          - stop the local DB/Redis containers"
	@echo "make migrate             - apply SQL migrations to the local Postgres (127.0.0.1:5433)"
	@echo "make migrate-refresh     - drop the local schema and re-apply all migrations"
	@echo "make seed                - migrate, then wipe and reload dev data in the local Postgres"
	@echo "make add-icon <name...>  - download Lucide icons, e.g. make add-icon eye eye-off"

# ---------- config.toml ----------
# Never prints secret values.
REQUIRED_KEYS := "auth jwt_secret" "database name" "database user" "database password" "redis password"
CFG_FN := cfg() { awk -v sec="[$$1]" -v key="$$2" '/^\[/{s=($$0==sec);next} s && $$1==key{sub(/^[^=]*=[ \t]*"?/,"");sub(/"?[ \t]*(\#.*)?$$/,"");print;exit}' config.toml; }

# Real config.toml location on a server: outside the repo, so it survives re-clones and CI checkouts.
# Override with CONFIG_FILE=/absolute/path (deploy.yml passes the CONFIG_FILE repo variable).
SERVER_CONFIG := $(if $(CONFIG_FILE),$(CONFIG_FILE),$(HOME)/crm/config.toml)

# Server setup (safe to re-run):
# 1. create $(SERVER_CONFIG) (moves an existing repo config.toml there, so DB passwords keep matching)
# 2. replace the repo config.toml with a symlink to it   3. generate [app] AppKey if missing, empty, or CHANGE_ME   4. CRLF -> LF, generate missing secrets, check
# 5. initialize deploy directories/permissions and run safe deployment via infra/deploy.sh
init:
	@command -v docker >/dev/null 2>&1 || { echo "Docker is not installed. Install Docker first."; exit 1; }
	@docker info >/dev/null 2>&1 || { echo "Docker daemon is not running. Start Docker and re-run 'make init'."; exit 1; }
	@docker compose version >/dev/null 2>&1 || { echo "Docker Compose plugin is missing."; exit 1; }
	@cfg="$(SERVER_CONFIG)"; \
	mkdir -p "$$(dirname "$$cfg")"; \
	if [ ! -f "$$cfg" ]; then \
	    if [ -f config.toml ] && [ ! -L config.toml ]; then \
	        cp config.toml "$$cfg" && echo "Moved config.toml to $$cfg (existing passwords kept)"; \
	    else \
	        cp config.example.toml "$$cfg" && echo "Created $$cfg from config.example.toml"; \
	    fi; \
	fi; \
	if [ -f config.toml ] && [ ! -L config.toml ]; then \
	    if cmp -s config.toml "$$cfg"; then rm -f config.toml; \
	    else mv config.toml "$$cfg.repo-backup" && echo "Repo config.toml differed from $$cfg, saved it as $$cfg.repo-backup"; fi; \
	fi; \
	ln -sfn "$$cfg" config.toml; \
	chmod 600 "$$cfg"; \
	echo "config.toml -> $$cfg"
	@/bin/sh infra/scripts/init-app-key.sh config.toml
	@/bin/sh infra/scripts/ensure-mail-section.sh config.toml
	@$(MAKE) --no-print-directory check-config
	@mkdir -p infra/nginx/maintenance infra/logs
	@chmod +x infra/deploy.sh
	@$(COMPOSE) up -d --wait postgres redis
	@$(COMPOSE) up -d --no-build nginx
	@$(MAKE) --no-print-directory deploy

# Read-only AppKey check. Never creates or changes the config and never prints the key.
define require_app_key
/bin/sh infra/scripts/check-app-key.sh "$(1)"
endef

.PHONY: check-app-key
check-app-key:
	@$(call require_app_key,config.toml)


# 1. create config.toml if missing   2. CRLF -> LF   3. fill empty / CHANGE_ME secrets with random values
# Safe to re-run: values that are already set are never touched.
config-init:
	@if [ ! -f config.toml ]; then \
	    cp config.example.toml config.toml && echo "Created config.toml from config.example.toml"; \
	fi
	@$(call require_app_key,config.toml)
	@/bin/sh infra/scripts/ensure-mail-section.sh config.toml
	@if grep -q "$$(printf '\r')" config.toml; then \
	    tr -d '\r' < config.toml > config.toml.tmp && cat config.toml.tmp > config.toml && rm -f config.toml.tmp; \
	    echo "Fixed config.toml: converted Windows (CRLF) line endings to LF"; \
	fi
	@if grep -Eq '^[ \t]*(jwt_secret|password)[ \t]*=[ \t]*"(CHANGE_ME)?"' config.toml; then \
	    rnd() { openssl rand -hex $$1 2>/dev/null || od -An -tx1 -N$$1 /dev/urandom | tr -d ' \n'; }; \
	    awk -v j="$$(rnd 32)" -v d="$$(rnd 24)" -v r="$$(rnd 24)" ' \
	        /^\[/ { sec = $$0 } \
	        $$0 ~ /^[ \t]*[a-z_]+[ \t]*=[ \t]*"(CHANGE_ME)?"[ \t]*(#.*)?$$/ { \
	            k = $$0; sub(/[ \t]*=.*/, "", k); sub(/^[ \t]*/, "", k); v = ""; \
	            if (sec == "[auth]" && k == "jwt_secret") v = j; \
	            else if (sec == "[database]" && k == "password") v = d; \
	            else if (sec == "[redis]" && k == "password") v = r; \
	            if (v != "") { sub(/"(CHANGE_ME)?"/, "\"" v "\""); print "Generated " sec " " k > "/dev/stderr" } \
	        } \
	        { print }' config.toml > config.toml.tmp && cat config.toml.tmp > config.toml && rm -f config.toml.tmp; \
	    chmod 600 config.toml; \
	fi

# Prepare config.toml, then required keys must be set, not CHANGE_ME, jwt_secret >= 32 chars
check-config: config-init
	@$(CFG_FN); \
	err=0; \
	for k in $(REQUIRED_KEYS); do \
	    v=$$(cfg $$k); \
	    if [ -z "$$v" ] || [ "$$v" = "CHANGE_ME" ]; then \
	        echo "config.toml: [$${k% *}] $${k#* } is empty or still CHANGE_ME"; err=1; \
	    fi; \
	done; \
	jwt=$$(cfg auth jwt_secret); \
	if [ -n "$$jwt" ] && [ "$$jwt" != "CHANGE_ME" ] && [ $${#jwt} -lt 32 ]; then \
	    echo "config.toml: [auth] jwt_secret must be at least 32 characters (openssl rand -hex 32)"; err=1; \
	fi; \
	if [ $$err -ne 0 ]; then echo "Fix config.toml, then run make again."; exit 1; fi; \
	echo "config.toml OK (tunnel: $(TUNNEL_PROFILE))"

# ---------- database event logging and confirmation ----------
# Destructive database targets ask the developer to type the database name or yes.
# They run without the prompt only when DB_CONFIRM=1, CONFIRM=yes or YES=1 is passed
# explicitly, or when the seed/migrate binary itself gets --yes.
# Usage: $(call db_confirm,<config file>,<what will happen>)
define db_confirm
@name=$$(awk '/^\[/{s=($$0=="[database]");next} s && $$1=="name"{sub(/^[^=]*=[ \t]*"?/,"");sub(/"?[ \t]*(#.*)?$$/,"");print;exit}' $(1)); \
if [ "$${DB_CONFIRM:-}" = "1" ] || [ "$$(echo "$${CONFIRM:-}" | tr 'A-Z' 'a-z')" = "yes" ] || [ "$${YES:-}" = "1" ]; then \
    echo "[db] confirmation skipped (DB_CONFIRM=1 / CONFIRM=yes / YES=1)"; \
elif [ ! -t 0 ]; then \
    echo "[db] $(2)"; \
    echo "[db] confirmation required, but input is not interactive; re-run with DB_CONFIRM=1"; exit 1; \
else \
    echo "[db] WARNING: $(2)"; \
    printf "[db] Type the database name '%s' or 'yes' to continue, anything else cancels: " "$$name"; \
    read -r answer || answer=""; \
    if [ "$$answer" = "yes" ] || { [ -n "$$name" ] && [ "$$answer" = "$$name" ]; }; then \
        echo "[db] confirmed"; \
    else \
        echo "[db] cancelled, nothing was changed"; exit 1; \
    fi; \
fi
endef
# Passed on to the seed binary when make already confirmed, so it does not ask twice.
SEED_YES = $(if $(filter 1,$(DB_CONFIRM))$(filter yes,$(CONFIRM))$(filter 1,$(YES)),--yes)

# ---------- docker ----------
deploy: check-config
	@chmod +x infra/deploy.sh
	@CONFIG_FILE="$$(readlink -f "$(CURDIR)/config.toml")" ./infra/deploy.sh
	@echo "Running at http://localhost:8080"
	@$(MAKE) --no-print-directory tunnel-url

docker-rebuild: check-config
	@APP_ONLY=1 NO_CACHE=1 CONFIG_FILE="$$(readlink -f "$(CURDIR)/config.toml")" ./infra/deploy.sh
	@echo "Running at http://localhost:8080"

docker-rebuild-app: check-config
	@APP_ONLY=1 CONFIG_FILE="$$(readlink -f "$(CURDIR)/config.toml")" ./infra/deploy.sh
	@echo "Running at http://localhost:8080"

# Apply infra changes (nginx.conf, compose) without rebuilding the app images.
# Also recreates postgres/redis if their /run/secrets/app_config mount went stale (e.g. after Vim replaced config.toml).
docker-rebuild-infra: check-config
	@echo "[infra] testing the Nginx config"
	$(CRM_TRACE)$(COMPOSE) run --rm --no-deps nginx nginx -t
	@for svc in postgres redis; do \
	    cid="$$($(COMPOSE) ps -q $$svc 2>/dev/null || true)"; \
	    if [ -n "$$cid" ] && ! $(COMPOSE) exec -T $$svc test -s /run/secrets/app_config 2>/dev/null; then \
	        echo "[infra] $$svc lost its config.toml mount; recreating $$svc..."; \
	        $(COMPOSE) up -d --wait --no-deps --force-recreate $$svc; \
	    fi; \
	done
	$(CRM_TRACE)$(COMPOSE) up -d --wait postgres redis
	$(CRM_TRACE)$(COMPOSE) up -d --wait --no-deps --force-recreate nginx
	@curl -fsS http://127.0.0.1:8080/nginx-health >/dev/null && echo "[infra] HTTP OK:  http://localhost:8080"

# Reload [mail] config.toml changes with zero downtime for users.
worker-restart: check-config
	$(CRM_TRACE)$(COMPOSE) up -d --no-deps --force-recreate worker

run: check-config
	$(CRM_TRACE)$(COMPOSE) --profile $(TUNNEL_PROFILE) up --build -d --remove-orphans || { \
	  echo "---- postgres / redis logs ----"; \
	  $(COMPOSE) logs --tail 80 postgres redis; \
	  exit 1; \
	}
	@echo "Running at http://localhost:8080"
	@$(MAKE) --no-print-directory tunnel-url

# ---------- migrate / seed on the Docker database (what make run uses; no Rust needed on the host) ----------
# Runs the migrate/seed binaries from the api image on the compose network, with api1's config secret.
docker-migrate: check-config
	@echo "[db] docker-migrate: applying migrations to the Docker database (make run)"
	$(CRM_TRACE)$(COMPOSE) build api1
	$(CRM_TRACE)$(COMPOSE) up -d --wait postgres redis
	$(CRM_TRACE)$(COMPOSE) run --rm --no-deps -e DB_CONFIRM -e CONFIRM api1 migrate $(SEED_YES)

# DESTRUCTIVE: deletes all data in the Docker database. APIs are stopped during the drop, then started again.
docker-migrate-refresh: check-config
	$(call db_confirm,config.toml,docker-migrate-refresh will DROP SCHEMA public CASCADE in the Docker database: every table and all data are deleted)
	@echo "[db] docker-migrate-refresh: building the api image and starting postgres"
	$(CRM_TRACE)$(COMPOSE) build api1
	$(CRM_TRACE)$(COMPOSE) up -d --wait postgres redis
	-$(CRM_TRACE)$(COMPOSE) stop api1 api2 worker
	@echo "[db] docker-migrate-refresh: dropping and recreating schema public"
	$(CRM_TRACE)$(COMPOSE) exec -T postgres sh -c '. /scripts/cfg.sh && psql -v ON_ERROR_STOP=1 -U "$$(cfg database user)" -d "$$(cfg database name)" -c "DROP SCHEMA IF EXISTS public CASCADE; CREATE SCHEMA public;"'
	@echo "[db] docker-migrate-refresh: schema public recreated, re-applying all migrations"
	$(CRM_TRACE)$(COMPOSE) run --rm --no-deps -e DB_CONFIRM=1 api1 migrate
	$(CRM_TRACE)$(COMPOSE) up -d --no-deps api1 api2
	@echo "[db] docker-migrate-refresh: done"

# Migrate, then wipe and reload dev data
docker-seed: docker-migrate
	$(call db_confirm,config.toml,docker-seed will TRUNCATE all CRM tables in the Docker database and reload dev data)
	@echo "[db] docker-seed: truncating and reseeding the Docker database"
	$(CRM_TRACE)$(COMPOSE) run --rm --no-deps -e ALLOW_DESTRUCTIVE_DEV_SEED=1 api1 seed --yes

# Server seed: creates one administrator only. Safe to rerun; never deletes or resets existing data.
# Optional initial password: export ADMIN_SEED_PASSWORD before running make seed-admin.
.PHONY: seed-admin
seed-admin: docker-migrate
	@echo "[db] seed-admin: creating one administrator in the Docker database if none exists"
	$(CRM_TRACE)$(COMPOSE) run --rm --no-deps -e ALLOW_DESTRUCTIVE_DEV_SEED=0 $(if $(filter undefined,$(origin ADMIN_SEED_PASSWORD)),,-e ADMIN_SEED_PASSWORD )api1 seed --admin-only

tunnel-url:
ifeq ($(TUNNEL_PROFILE),quick)
	@for i in $$(seq 1 30); do \
	    url=$$($(COMPOSE) --profile quick logs tunnel-quick 2>/dev/null | grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' | grep -v '^https://api\.trycloudflare\.com$$' | tail -1); \
	    if [ -n "$$url" ]; then echo "Public at $$url"; exit 0; fi; sleep 1; \
	done; echo "Tunnel URL not ready yet, run: make tunnel-url"
else
	@echo "Public at your Cloudflare named tunnel hostname"
endif

tunnel-restart: check-config
ifeq ($(TUNNEL_PROFILE),quick)
	$(CRM_TRACE)$(COMPOSE) --profile quick up -d --no-deps --force-recreate tunnel-quick
else
	$(CRM_TRACE)$(COMPOSE) --profile named up -d --no-deps --force-recreate tunnel-token
	$(CRM_TRACE)$(COMPOSE) --profile named up -d --no-deps --force-recreate tunnel
endif
	@$(MAKE) --no-print-directory tunnel-url

down:
	$(CRM_TRACE)$(COMPOSE) $(ALL_PROFILES) down

logs:
	$(CRM_TRACE)$(COMPOSE) $(ALL_PROFILES) logs -f

ps:
	$(CRM_TRACE)$(COMPOSE) $(ALL_PROFILES) ps

# ---------- cleanup ----------
# Stop containers and delete the CRM images (keeps the database volumes)
docker-clean:
	$(CRM_TRACE)$(COMPOSE) $(ALL_PROFILES) down --remove-orphans
	-$(CRM_TRACE)docker image rm -f $(API_IMAGE) $(WEB_IMAGE)
	$(CRM_TRACE)docker image prune -f

# Same, plus wipe Postgres/Redis data and the tunnel volume (DESTRUCTIVE)
docker-clean-all:
	$(call db_confirm,config.toml,docker-clean-all will delete the Docker volumes: Postgres data and Redis data and the tunnel volume)
	@echo "[db] docker-clean-all: stopping containers and deleting volumes"
	$(CRM_TRACE)$(COMPOSE) $(ALL_PROFILES) down --remove-orphans --volumes
	-$(CRM_TRACE)docker image rm -f $(API_IMAGE) $(WEB_IMAGE)
	$(CRM_TRACE)docker image prune -f
	@echo "[db] docker-clean-all: done"

# Delete the Rust target/ folder
clean:
	$(CRM_TRACE)cargo clean

# ---------- local (no Docker for api/frontend, no tunnel) ----------
LOCAL_COMPOSE = CONFIG_FILE=../config.local.toml docker compose -p crm-local -f infra/docker-compose.yaml -f infra/docker-compose.local.yaml

# Use Dioxus's dx, not Homebrew Deno's dx
DX ?= $(HOME)/.cargo/bin/dx

.PHONY: local-config local-infra api-local web-local run-local local-down migrate migrate-refresh seed

# Host-reachable Postgres from `make local-infra` (port 5433). This is not the
# `make run` database, which has no published port and migrates inside the API container.
migrate: local-infra
	@echo "[db] migrate: applying migrations to the local Postgres (127.0.0.1:5433)"
	$(CRM_TRACE)APP_CONFIG=config.local.toml cargo run -p backend --bin migrate -- $(SEED_YES)

migrate-refresh: local-infra
	$(call db_confirm,config.local.toml,migrate-refresh will DROP SCHEMA public CASCADE in the local database: every table and all data are deleted)
	@echo "[db] migrate-refresh: dropping and recreating schema public in the local database"
	$(CRM_TRACE)$(LOCAL_COMPOSE) exec -T postgres sh -c '. /scripts/cfg.sh && psql -v ON_ERROR_STOP=1 -U "$$(cfg database user)" -d "$$(cfg database name)" -c "DROP SCHEMA IF EXISTS public CASCADE; CREATE SCHEMA public;"'
	@echo "[db] migrate-refresh: schema public recreated, re-applying all migrations"
	$(CRM_TRACE)$(MAKE) --no-print-directory migrate
	@echo "[db] migrate-refresh: done"

seed: migrate
	$(call db_confirm,config.local.toml,seed will TRUNCATE all CRM tables in the local database and reload dev data)
	@echo "[db] seed: truncating and reseeding the local database"
	$(CRM_TRACE)APP_CONFIG=config.local.toml ALLOW_DESTRUCTIVE_DEV_SEED=1 cargo run -p backend --bin seed -- --yes

local-config: check-config
	@test -f config.local.toml || (sed -e 's/^host = "postgres"/host = "localhost"/' -e 's/^host = "redis"/host = "localhost"/' -e 's/^port = 5432/port = 5433/' -e 's/^port = 6379/port = 6380/' config.toml > config.local.toml && echo "Created config.local.toml")
	@$(call require_app_key,config.local.toml)

local-infra: local-config
	$(CRM_TRACE)$(LOCAL_COMPOSE) up -d --wait postgres redis

api-local: local-config
	$(CRM_TRACE)APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api

web-local:
	$(CRM_TRACE)cd frontend && $(DX) serve --platform web --port 8081

run-local: local-infra
	@echo "API: http://localhost:3000  |  App: http://localhost:8081  |  Ctrl+C stops both"
	@trap 'kill 0' INT TERM EXIT; \
	    APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api & \
	    (cd frontend && $(DX) serve --platform web --port 8081) & \
	    wait

local-down:
	$(CRM_TRACE)$(LOCAL_COMPOSE) down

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
