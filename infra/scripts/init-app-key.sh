#!/bin/sh
# Used by "make init": make sure [app] AppKey holds a real value.
# Generates a random AppKey only when it is missing, empty, or still CHANGE_ME.
# An existing real AppKey and every other setting are left untouched.
# Writes through a symlink (never replaces it) and never prints the key.
set -u
cfg="${1:-config.toml}"

if [ -L "$cfg" ] && [ ! -e "$cfg" ]; then
    echo "Error: $cfg is a broken symlink; cannot set [app] AppKey." >&2
    exit 1
fi
if [ ! -f "$cfg" ] || [ ! -r "$cfg" ] || [ ! -w "$cfg" ]; then
    echo "Error: $cfg is missing or not writable; cannot set [app] AppKey." >&2
    exit 1
fi

# Already valid: nothing to do.
if /bin/sh infra/scripts/check-app-key.sh "$cfg" >/dev/null 2>&1; then
    exit 0
fi

key="$(openssl rand -hex 32 2>/dev/null || true)"
if [ "${#key}" -ne 64 ]; then
    key="$(od -An -tx1 -N32 /dev/urandom | tr -d ' \n')"
fi
if [ "${#key}" -ne 64 ]; then
    echo "Error: could not generate a random AppKey." >&2
    exit 1
fi

dir="$(dirname "$cfg")"
tmp="$(mktemp "$dir/.appkey.XXXXXX")" || { echo "Error: could not create a temporary file next to $cfg." >&2; exit 1; }
trap 'rm -f "$tmp"' EXIT INT TERM

APPKEY_NEW="$key" awk '
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function is_app_header(t,   endpos, h, rest) {
    if (substr(t, 1, 1) != "[" || substr(t, 1, 2) == "[[") return 0
    endpos = index(t, "]")
    if (endpos == 0) return 0
    h = trim(substr(t, 2, endpos - 2))
    rest = trim(substr(t, endpos + 1))
    return (h == "app" || h == "\"app\"" || h == SQ "app" SQ) && (rest == "" || substr(rest, 1, 1) == HASH)
}
function key_of(t,   eq) { eq = index(t, "="); if (eq == 0) return ""; return trim(substr(t, 1, eq - 1)) }
function is_appkey_name(k) { return k == "AppKey" || k == "\"AppKey\"" || k == SQ "AppKey" SQ }
function value_of(t,   eq, v) {
    eq = index(t, "=")
    v = trim(substr(t, eq + 1))
    sub(/[ \t]*#.*$/, "", v)
    v = trim(v)
    if (length(v) >= 2) {
        q = substr(v, 1, 1)
        if ((q == "\"" || q == SQ) && substr(v, length(v), 1) == q) v = substr(v, 2, length(v) - 2)
    }
    return trim(v)
}
function placeholder(v) { return v == "" || index(v, "CHANGE_ME") == 1 }
BEGIN {
    CR = sprintf("%c", 13); SQ = sprintf("%c", 39); HASH = sprintf("%c", 35)
    n = 0; crlf = 0
}
{
    line = $0
    if (index(line, CR) > 0) crlf = 1
    sub(CR "$", "", line)
    lines[++n] = line
}
END {
    section = ""; app_header = 0; last_app = 0
    count = 0
    for (i = 1; i <= n; i++) {
        t = trim(lines[i])
        if (t == "" || substr(t, 1, 1) == HASH) { if (section == "app" && t != "") last_app = i; continue }
        if (substr(t, 1, 1) == "[") {
            section = is_app_header(t) ? "app" : "other"
            if (section == "app" && !app_header) { app_header = i; last_app = i }
            continue
        }
        k = key_of(t)
        if (k == "") continue
        hit = 0
        if (section == "app" && is_appkey_name(k)) hit = 1
        if (section == "") { nk = k; gsub(/[ \t]/, "", nk); if (nk == "app.AppKey") hit = 1 }
        if (hit) { count++; idx = i }
        if (section == "app") last_app = i
    }
    eol = crlf ? CR : ""
    new = ENVIRON["APPKEY_NEW"]
    action = "none"
    if (count > 1) {
        action = "duplicate"
    } else if (count == 1) {
        if (placeholder(value_of(lines[idx]))) {
            orig = lines[idx]
            indent = orig; sub(/[^ \t].*$/, "", indent)
            k = substr(orig, length(indent) + 1); sub(/[ \t]*=.*$/, "", k)
            # keep a trailing comment, if any
            rest = orig; sub(/^[^=]*=/, "", rest)
            comment = ""
            if (match(rest, /[ \t]+#.*$/)) comment = substr(rest, RSTART)
            lines[idx] = indent k " = \"" new "\"" comment
            action = "replaced"
        }
    } else if (app_header) {
        for (i = n; i >= last_app + 1; i--) lines[i + 1] = lines[i]
        lines[last_app + 1] = "AppKey = \"" new "\""
        n++
        action = "added"
    } else {
        if (n > 0 && trim(lines[n]) != "") lines[++n] = ""
        lines[++n] = "[app]"
        lines[++n] = "AppKey = \"" new "\""
        action = "section"
    }
    for (i = 1; i <= n; i++) print lines[i] eol
    print action > "/dev/stderr"
}
' "$cfg" > "$tmp" 2> "$tmp.action"
rc=$?
action="$(cat "$tmp.action" 2>/dev/null)"; rm -f "$tmp.action"
if [ $rc -ne 0 ]; then
    echo "Error: could not update [app] AppKey in $cfg." >&2
    exit 1
fi

case "$action" in
    replaced|added|section)
        # cat writes into the existing file, so a symlinked config.toml stays a symlink.
        cat "$tmp" > "$cfg" || { echo "Error: could not write $cfg." >&2; exit 1; }
        case "$action" in
            replaced) echo "Generated [app] AppKey in $cfg (was missing, empty, or CHANGE_ME)" ;;
            added)    echo "Generated [app] AppKey in $cfg (added under [app])" ;;
            section)  echo "Generated [app] AppKey in $cfg (added [app] section)" ;;
        esac
        ;;
    duplicate)
        echo "Error: [app] AppKey appears more than once in $cfg. Keep a single AppKey, then run make init again." >&2
        exit 1
        ;;
esac

# Final check: refuse if AppKey is still not valid. Never prints the key.
/bin/sh infra/scripts/check-app-key.sh "$cfg"
