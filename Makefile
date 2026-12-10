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