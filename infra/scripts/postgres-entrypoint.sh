#!/bin/sh
set -eu
. /scripts/cfg.sh
export POSTGRES_DB="$(cfg database name)"
export POSTGRES_USER="$(cfg database user)"
export POSTGRES_PASSWORD="$(cfg database password)"
exec docker-entrypoint.sh postgres
