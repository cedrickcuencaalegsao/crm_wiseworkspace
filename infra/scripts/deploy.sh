#!/usr/bin/env bash
# Usage: bash infra/scripts/deploy.sh <git-sha>
set -euo pipefail

TAG="${1:-latest}"
PREFIX="ghcr.io/cedrickcuencaalegsao/crm"

# Get the latest compose files, nginx and scripts (this folder is deploy-only)
git fetch --quiet origin main
git reset --hard origin/main

export API_IMAGE="${PREFIX}-api:${TAG}"
export WEB_IMAGE="${PREFIX}-web:${TAG}"
COMPOSE="docker compose -f infra/docker-compose.yaml"

echo "Deploying ${TAG}"
$COMPOSE pull api1 api2 web

# Make sure the database and cache are up (no-op if already running)
$COMPOSE up -d --wait postgres redis

# Rolling restart: one API at a time, wait until healthy before the next
$COMPOSE up -d --no-deps --wait api1
$COMPOSE up -d --no-deps --wait api2
$COMPOSE up -d --no-deps web

# Clean up old images so the disk doesn't fill up
docker image prune -f

echo "Deployed ${TAG}"