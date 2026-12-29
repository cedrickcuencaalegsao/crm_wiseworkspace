#!/usr/bin/env bash
# Safe Docker deployment script for Wise Workspace with independent Nginx maintenance fallback.
# Usage:
#   ./infra/deploy.sh              # standard cached build + zero-broken-page swap
#   NO_CACHE=1 ./infra/deploy.sh   # full --no-cache rebuild while keeping nginx on 503 maintenance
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

has_mail_config() {
  grep -Eq '^[ \t]*\[mail\][ \t]*$' "${CONFIG_FILE}"
}

# Recreate postgres or redis if their /run/secrets/app_config mount went stale
# (for example, after an editor like Vim replaced config.toml's inode on macOS).
ensure_infra_ready() {
  local svc="" cid=""
  for svc in postgres redis; do
    cid="$(compose ps -q "${svc}" 2>/dev/null || true)"
    if [ -n "${cid}" ] && ! compose exec -T "${svc}" test -s /run/secrets/app_config 2>/dev/null; then
      log "Service ${svc} lost its /run/secrets/app_config mount; recreating ${svc}..."
      compose up -d --wait --no-deps --force-recreate "${svc}"
    fi
  done
  compose up -d --wait postgres redis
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

wait_for_running() {
  local service="$1"
  local cid=""
  local status=""
  sleep 3
  cid="$(compose ps -q "${service}" | head -n 1)"
  if [ -n "${cid}" ]; then
    status="$(docker inspect --format '{{.State.Status}}' "${cid}" 2>/dev/null || echo "unknown")"
    if [ "${status}" = "running" ]; then
      log "Service ${service} is running."
      return 0
    fi
  fi
  log "ERROR: Service ${service} is not running (status: ${status:-missing})."
  compose logs --tail 50 "${service}" || true
  return 1
}

on_failure() {
  local exit_code="$?"
  log "================================================================"
  log "DEPLOYMENT FAILED (exit code: ${exit_code})"
  log "Maintenance mode REMAINS ENABLED (${MAINT_FLAG})."
  log "Nginx is still serving HTTP 503 maintenance.html to users."
  notify_clients maintenance || true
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

# Realtime maintenance signal for open browser tabs.
# Publishes {"resource":"deploy","state":"maintenance"|"updated"} on the Redis
# channel crm:refresh. api1/api2 already forward that channel to SSE clients,
# and the frontend sends every tab to the real maintenance.html page.
# Best effort: a failed publish never fails the deployment, because tabs that
# miss the event still fall back to the 503 checks in the frontend.
# The Redis password is read inside the redis container from config.toml
# (/run/secrets/app_config) and is never printed.
notify_clients() {
  local state="$1"
  local payload="{\"resource\":\"deploy\",\"state\":\"${state}\"}"
  local receivers=""
  if [ -z "$(compose ps -q redis 2>/dev/null || true)" ]; then
    log "Redis is not running; skipped deploy event '${state}'."
    return 0
  fi
  receivers="$(compose exec -T redis sh -c '
    cfg() {
      awk -v sec="[$1]" -v key="$2" '"'"'
        { sub(/\r$/, "") }
        /^\[/ { in_sec = ($0 == sec); next }
        in_sec && $1 == key {
          sub(/^[^=]*=[ \t]*"/, ""); sub(/"[ \t]*(#.*)?$/, ""); print; exit
        }'"'"' /run/secrets/app_config
    }
    REDISCLI_AUTH="$(cfg redis password)" exec redis-cli --no-auth-warning PUBLISH crm:refresh "$1"
  ' _ "${payload}" 2>/dev/null || true)"
  case "${receivers}" in
    ''|*[!0-9]*)
      log "WARNING: could not publish deploy event '${state}' to Redis (clients fall back to 503 checks)."
      ;;
    *)
      log "Published deploy event '${state}' on crm:refresh (${receivers} API subscriber(s))."
      ;;
  esac
  return 0
}

trap on_failure ERR

main() {
  resolve_config
  local tunnel_profile
  tunnel_profile="$(detect_tunnel_profile)"

  log "Starting safe deployment (tunnel profile: ${tunnel_profile}, no_cache: ${NO_CACHE:-0})"
  log "Config: ${CONFIG_FILE}"

  # Ensure independent nginx is running without rebuilding or recreating it.
  if [ -z "$(compose ps -q nginx 2>/dev/null || true)" ]; then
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

  # 2b. Ensure Postgres and Redis are healthy (repairing stale config mounts if needed),
  #     then tell every open tab in realtime to show the maintenance page.
  ensure_infra_ready
  notify_clients maintenance
  sleep "${MAINT_NOTIFY_WAIT_SECS:-2}"

  # 3. Preserve last known working images for rollback.
  if docker image inspect "${API_IMAGE}" >/dev/null 2>&1; then
    docker tag "${API_IMAGE}" "${API_ROLLBACK_IMAGE}"
    log "Tagged rollback image: ${API_ROLLBACK_IMAGE}"
  fi
  if docker image inspect "${WEB_IMAGE}" >/dev/null 2>&1; then
    docker tag "${WEB_IMAGE}" "${WEB_ROLLBACK_IMAGE}"
    log "Tagged rollback image: ${WEB_ROLLBACK_IMAGE}"
  fi

  # 4. Database and cache were already verified in step 2b (without touching nginx).

  # 5. Build new application images (Axum API + mail worker + Dioxus web).
  if [ "${NO_CACHE:-0}" = "1" ]; then
    log "Building new Docker images for api1, api2, and web (--no-cache)..."
    compose build --no-cache api1 api2 web
  else
    log "Building new Docker images for api1, api2, and web..."
    compose build api1 api2 web
  fi

  # 6. Replace ONLY the application containers (--no-deps keeps nginx untouched).
  log "Replacing api1, api2, and web containers (nginx remains untouched)..."
  compose up -d --no-deps --force-recreate api1 api2 web

  if has_mail_config; then
    log "Replacing mail worker container..."
    compose up -d --no-deps --force-recreate worker
  else
    log "No [mail] section in config.toml; skipping mail worker."
  fi

  # 7. Wait for Docker health checks on all app containers.
  log "Waiting for Docker health checks..."
  wait_for_healthy api1
  wait_for_healthy api2
  wait_for_healthy web
  if has_mail_config; then
    wait_for_running worker
  fi

  # 8. Verify Axum API and Dioxus frontend responses directly inside the containers.
  log "Verifying Axum /api/health on api1 and api2..."
  compose exec -T api1 curl -fsS http://127.0.0.1:3000/api/health | grep -qx "ok"
  compose exec -T api2 curl -fsS http://127.0.0.1:3000/api/health | grep -qx "ok"

  log "Verifying Dioxus frontend on web..."
  compose exec -T web wget -qO- http://127.0.0.1:8080/health | grep -qx "ok"
  compose exec -T web wget -qO- http://127.0.0.1:8080/ | grep -qi "<!doctype html>"

  # Ensure tunnel is up if configured (does not restart nginx).
  compose --profile "${tunnel_profile}" up -d --no-deps --no-recreate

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
    notify_clients maintenance
    exit 1
  fi

  # 11. Tell tabs that are still on the app (and did not get the maintenance page)
  #     that the update finished. maintenance.html itself polls and returns on its own.
  notify_clients updated

  log "Deployment succeeded! Public web=${live_web_code}, api=${live_api_code}. Nginx was not restarted."
}

main "$@"
