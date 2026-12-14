# usage: cfg <section> <key>   (reads /run/secrets/app_config)
# Tolerates CRLF line endings (config.toml edited on Windows).
cfg() {
  awk -v sec="[$1]" -v key="$2" '
    { sub(/\r$/, "") }
    /^\[/ { in_sec = ($0 == sec); next }
    in_sec && $1 == key {
      sub(/^[^=]*=[ \t]*"/, ""); sub(/"[ \t]*(#.*)?$/, ""); print; exit
    }' /run/secrets/app_config
}