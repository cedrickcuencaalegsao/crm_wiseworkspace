#!/bin/sh
set -eu

src="${APP_CONFIG:-}"
if [ -n "$src" ] && [ -f "$src" ]; then
  dest=/home/app/app_config
  cp "$src" "$dest"
  chown app:app "$dest"
  chmod 0400 "$dest"
  export APP_CONFIG="$dest"
fi

exec setpriv --reuid=app --regid=app --init-groups --inh-caps=-all "$@"
