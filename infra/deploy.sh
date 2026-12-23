#!/usr/bin/env bash
# Safe Docker deployment script for Wise Workspace with independent Nginx maintenance fallback.
# Usage:
#   ./infra/deploy.sh              # standard cached build + zero-broken-page swap
#   NO_CACHE=1 ./infra/deploy.sh   # full --no-cache rebuild while keeping nginx on 503 maintenance
#   APP_ONLY=1 NO_CACHE=1 ./infra/deploy.sh  # rebuild only app images (requires 'make init' first)
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INFRA_DIR="${ROOT_DIR}/infra"
MAINT_DIR="${INFRA_DIR}/nginx/maintenance"
MAINT_FLAG="${MAINT_DIR}/maintenance.flag"
LOG_DIR="${INFRA_DIR}/logs"
TIMESTAMP="$(date +%Y%m%d-%H%M%S)"
LOG_FILE="${LOG_DIR}/deploy-${TIMESTAMP}.log"

API_IMAGE="${API_IMAGE:-crm-api:dev}"
WEB_IMAGE="${WEB_IMAGE:-crm-web:dev}"
API_ROLLBACK_IMAGE="${API_IMAGE%:*}:last-good"
WEB_ROLLBACK_IMAGE="${WEB_IMAGE%:*}:last-good"
PUBLIC_URL="${PUBLIC_URL:-http://127.0.0.1:8080}"
HEALTH_TIMEOUT_SECS="${HEALTH_TIMEOUT_SECS:-120}"

mkdir -p "${LOG_DIR}" "${MAINT_DIR}"
exec > >(tee -a "${LOG_FILE}") 2>&1

log() {
  printf '[%s] %s\n' "$(date '+%Y-%m-%d %H:%M:%S %Z')" "$*"
}

resolve_config() {
  local cfg="${CONFIG_FILE:-${ROOT_DIR}/config.toml}"
  if [ ! -e "${cfg}" ]; then
    log "ERROR: config.toml not found at ${cfg}. Run 'make init' or set CONFIG_FILE."
    exit 1
  fi
  CONFIG_FILE="$(readlink -f "${cfg}")"
  export CONFIG_FILE
}

compose() {
  CONFIG_FILE="${CONFIG_FILE}" docker compose \
    -f "${INFRA_DIR}/docker-compose.yaml" \
    -f "${INFRA_DIR}/docker-compose.tunnel.yaml" \
    "$@"
}

detect_tunnel_profile() {
  local token=""
  token="$(awk '{sub(/\r$/,"")} /^\[/{s=($0=="[cloudflare]");next} s && $1=="tunnel_token"{sub(/^[^=]*=[ \t]*"/,"");sub(/".*$/,"");print;exit}' "${CONFIG_FILE}" 2>/dev/null || true)"
  if [ -n "${token}" ] && [ "${token}" != "paste-your-tunnel-token-here" ]; then
    echo "named"
  else
    echo "quick"
  fi
}

log_tunnel_url() {
  local tunnel_profile="$1"
  local url=""
  if [ "${tunnel_profile}" = "named" ]; then
    log "Public tunnel: Cloudflare named tunnel (check your configured hostname)."
    return 0
  fi

  url="$(compose --profile quick logs tunnel-quick 2>/dev/null | grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' | tail -1 || true)"
  if [ -n "${url}" ]; then
    log "Public tunnel: ${url}"
  else
    log "Public tunnel: not running or URL not ready yet (run 'make tunnel-url' to check)."
  fi
}

wait_for_healthy() {
  local service="$1"
  local deadline=$(( $(date +%s) + HEALTH_TIMEOUT_SECS ))
  local cid=""
  local status=""

  while [ "$(date +%s)" -lt "${deadline}" ]; do
    cid="$(compose ps -q "${service}" | head -n 1)"
    if [ -n "${cid}" ]; then
      status="$(docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "${cid}" 2>/dev/null || echo "unknown")"
      if [ "${status}" = "healthy" ]; then
        log "Service ${service} is healthy."
        return 0
      fi
      if [ "${status}" = "unhealthy" ] || [ "${status}" = "exited" ] || [ "${status}" = "dead" ]; then
        log "ERROR: Service ${service} entered bad state: ${status}"
        compose logs --tail 50 "${service}" || true
        return 1
      fi
    fi
    sleep 2
  done

  log "ERROR: Timed out waiting for ${service} to become healthy (last status: ${status:-missing})."
  compose logs --tail 50 "${service}" || true
  return 1
}

on_failure() {
  local exit_code="$?"
  log "================================================================"
  log "DEPLOYMENT FAILED (exit code: ${exit_code})"
  log "Maintenance mode REMAINS ENABLED (${MAINT_FLAG})."
  log "Nginx is still serving HTTP 503 maintenance.html to users."
  log "Full log: ${LOG_FILE}"
  log ""
  log "To roll back to the last known working images:"
  log "  docker tag ${API_ROLLBACK_IMAGE} ${API_IMAGE}"
  log "  docker tag ${WEB_ROLLBACK_IMAGE} ${WEB_IMAGE}"
  log "  CONFIG_FILE=${CONFIG_FILE} docker compose -f infra/docker-compose.yaml -f infra/docker-compose.tunnel.yaml up -d --no-deps --force-recreate api1 api2 web"
  log "  # Wait until api1, api2, and web report (healthy) in 'docker compose ps', then disable maintenance:"
  log "  rm -f ${MAINT_FLAG}"
  log "================================================================"
  exit "${exit_code}"
}

trap on_failure ERR

main() {
  resolve_config
  local tunnel_profile
  tunnel_profile="$(detect_tunnel_profile)"

  log "Starting safe deployment (tunnel profile: ${tunnel_profile}, no_cache: ${NO_CACHE:-0}, app_only: ${APP_ONLY:-0})"
  log "Config: ${CONFIG_FILE}"

  # Ensure independent nginx is running without rebuilding or recreating it.
  if [ -z "$(compose ps -q nginx 2>/dev/null || true)" ]; then
    if [ "${APP_ONLY:-0}" = "1" ]; then
      log "ERROR: nginx is not running. Run 'make init' first."
      exit 1
    fi
    log "Nginx is not running yet; starting independent nginx container..."
    compose up -d --no-build nginx
  else
    log "Independent nginx container is already running (will NOT be restarted)."
  fi

  # 1. Enable Docker-level maintenance mode BEFORE touching app containers.
  log "Activating Docker-level maintenance mode..."
  printf 'enabled_at=%s\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" > "${MAINT_FLAG}"

  # 2. Verify Nginx immediately serves HTTP 503.
  local maint_code=""
  for _ in 1 2 3 4 5; do
    maint_code="$(curl -s -o /dev/null -w '%{http_code}' "${PUBLIC_URL}/" || echo "000")"
    if [ "${maint_code}" = "503" ]; then
      break
    fi
    sleep 1
  done
  if [ "${maint_code}" != "503" ]; then
    log "ERROR: Expected HTTP 503 from ${PUBLIC_URL}/ after enabling maintenance, got ${maint_code}."
    exit 1
  fi
  log "Verified: ${PUBLIC_URL}/ is serving HTTP 503 maintenance page."

  # 3. Preserve last known working images for rollback.
  if docker image inspect "${API_IMAGE}" >/dev/null 2>&1; then
    docker tag "${API_IMAGE}" "${API_ROLLBACK_IMAGE}"
    log "Tagged rollback image: ${API_ROLLBACK_IMAGE}"
  fi
  if docker image inspect "${WEB_IMAGE}" >/dev/null 2>&1; then
    docker tag "${WEB_IMAGE}" "${WEB_ROLLBACK_IMAGE}"
    log "Tagged rollback image: ${WEB_ROLLBACK_IMAGE}"
  fi

  # 4. Ensure database and cache are up (without touching nginx).
  if [ "${APP_ONLY:-0}" = "1" ]; then
    for svc in postgres redis; do
      if [ -z "$(compose ps -q --status running "${svc}" 2>/dev/null || true)" ]; then
        log "ERROR: ${svc} is not running. Run 'make init' first."
        exit 1
      fi
    done
  else
    compose up -d --wait postgres redis
  fi

  # 5. Build new application images (api1 and api2 share crm-api:dev, so build api1 once + web).
  if [ "${NO_CACHE:-0}" = "1" ]; then
    log "Building new Docker images for api and web (--no-cache)..."
    compose build --no-cache api1 web
  else
    log "Building new Docker images for api and web..."
    compose build api1 web
  fi

  # 6. Replace ONLY the application containers (--no-deps keeps nginx untouched).
  log "Replacing api1, api2, and web containers (nginx remains untouched)..."
  compose up -d --no-deps --force-recreate api1 api2 web

  # 7. Wait for Docker health checks on all app containers.
  log "Waiting for Docker health checks..."
  wait_for_healthy api1
  wait_for_healthy api2
  wait_for_healthy web

  # 8. Verify Axum API and Dioxus frontend responses directly inside the containers.
  log "Verifying Axum /api/health on api1 and api2..."
  compose exec -T api1 curl -fsS http://127.0.0.1:3000/api/health | grep -qx "ok"
  compose exec -T api2 curl -fsS http://127.0.0.1:3000/api/health | grep -qx "ok"

  log "Verifying Dioxus frontend on web..."
  compose exec -T web wget -qO- http://127.0.0.1:8080/health | grep -qx "ok"
  compose exec -T web wget -qO- http://127.0.0.1:8080/ | grep -qi "<!doctype html>"

  # Ensure tunnel is up if configured (does not restart nginx; skipped on APP_ONLY rebuilds).
  if [ "${APP_ONLY:-0}" != "1" ]; then
    compose --profile "${tunnel_profile}" up -d --no-deps --no-recreate
  fi

  # 9. Disable maintenance mode ONLY after every check passes.
  log "All checks passed. Disabling maintenance mode..."
  rm -f "${MAINT_FLAG}"

  # 10. Final end-to-end verification through Nginx (allow time for Nginx 5s DNS resolver refresh).
  local live_web_code="000" live_api_code="000"
  for _ in $(seq 1 15); do
    live_web_code="$(curl -s -o /dev/null -w '%{http_code}' "${PUBLIC_URL}/" || echo "000")"
    live_api_code="$(curl -s -o /dev/null -w '%{http_code}' "${PUBLIC_URL}/api/health" || echo "000")"
    if [ "${live_web_code}" = "200" ] && [ "${live_api_code}" = "200" ]; then
      break
    fi
    sleep 1
  done
  if [ "${live_web_code}" != "200" ] || [ "${live_api_code}" != "200" ]; then
    log "ERROR: Post-cutover check failed (web=${live_web_code}, api=${live_api_code}). Re-enabling maintenance!"
    printf 're_enabled_at=%s\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" > "${MAINT_FLAG}"
    exit 1
  fi

  log "Deployment succeeded! Public web=${live_web_code}, api=${live_api_code}. Nginx was not restarted."
  log_tunnel_url "${tunnel_profile}"
}

main "$@"