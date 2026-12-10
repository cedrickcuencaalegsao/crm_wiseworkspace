COMPOSE := docker compose -f infra/docker-compose.yaml

.DEFAULT_GOAL := help
.PHONY: help check-config run docker-rebuild down logs ps

help:
	@echo "make run             - rebuild changed images and start (fast)"
	@echo "make docker-rebuild  - stop, rebuild from scratch with no cache, start (slow)"
	@echo "make down            - stop and remove the containers"
	@echo "make logs            - follow logs from all services"
	@echo "make ps              - show container status"

check-config:
	@test -f config.toml || (echo "config.toml is missing. Run: cp config.example.toml config.toml" && exit 1)

run: check-config
	$(COMPOSE) up --build -d --remove-orphans
	@echo "Running at http://localhost:8080"

docker-rebuild: check-config
	$(COMPOSE) down
	$(COMPOSE) build --no-cache
	$(COMPOSE) up -d --remove-orphans
	@echo "Running at http://localhost:8080"

down:
	$(COMPOSE) down

logs:
	$(COMPOSE) logs -f

ps:
	$(COMPOSE) ps
# ---------- local (no Docker for api/frontend) ----------
LOCAL_COMPOSE = CONFIG_FILE=../config.local.toml docker compose -p crm-local -f infra/docker-compose.yaml -f infra/docker-compose.local.yaml

.PHONY: local-config local-infra api-local web-local run-local local-down

local-config:
	@test -f config.toml || (echo "config.toml is missing" && exit 1)
	@test -f config.local.toml || (sed -e 's/^host = "postgres"/host = "localhost"/' -e 's/^host = "redis"/host = "localhost"/' -e 's/^port = 5432/port = 5433/' -e 's/^port = 6379/port = 6380/' config.toml > config.local.toml && echo "Created config.local.toml")

local-infra: local-config
	$(LOCAL_COMPOSE) up -d --wait postgres redis

api-local: local-config
	APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api

web-local:
	cd frontend && dx serve --platform web --port 8081

run-local: local-infra
	@echo "API: http://localhost:3000  |  App: http://localhost:8081  |  Ctrl+C stops both"
	@APP_CONFIG=config.local.toml INSTANCE_NAME=local RUST_LOG=info cargo run -p backend --bin api & \
	    (cd frontend && dx serve --platform web --port 8081) & \
	    wait

local-down:
	$(LOCAL_COMPOSE) down
