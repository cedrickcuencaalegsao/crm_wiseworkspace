# usage: cfg <section> <key>   (reads /run/secrets/app_config)
cfg() {
  awk -v sec="[$1]" -v key="$2" '
    /^\[/ { in_sec = ($0 == sec); next }
    in_sec && $1 == key {
      sub(/^[^=]*=[ \t]*"/, ""); sub(/"[ \t]*(#.*)?$/, ""); print; exit
    }' /run/secrets/app_config
}
