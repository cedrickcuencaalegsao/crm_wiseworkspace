#!/bin/sh
set -eu
. /scripts/cfg.sh
exec docker-entrypoint.sh redis-server \
  --requirepass "$(cfg redis password)" \
  --appendonly yes
