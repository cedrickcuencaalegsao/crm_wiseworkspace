#!/bin/sh
# Read-only check that [app] AppKey is set. Never prints configuration values.
set -u
cfg="${1:-config.toml}"
if [ ! -f "$cfg" ] || [ ! -r "$cfg" ]; then
    echo "Error: $cfg is missing or unreadable. Set AppKey under [app] before starting the app." >&2
    exit 1
fi
if ! awk '
function trim(s) {
    sub(/^[ \t]+/, "", s)
    sub(/[ \t]+$/, "", s)
    return s
}
BEGIN {
    CR = sprintf("%c", 13)
    SQ = sprintf("%c", 39)
    HASH = sprintf("%c", 35)
    section = ""
    count = 0
    valid = 0
}
{
    t = $0
    gsub(CR, "", t)
    t = trim(t)
    if (t == "" || substr(t, 1, 1) == HASH) next
    if (substr(t, 1, 1) == "[") {
        section = "other"
        if (substr(t, 1, 2) != "[[" && index(t, "]") > 0) {
            endpos = index(t, "]")
            h = trim(substr(t, 2, endpos - 2))
            rest = trim(substr(t, endpos + 1))
            if ((h == "app" || h == "\"app\"" || h == SQ "app" SQ) && (rest == "" || substr(rest, 1, 1) == HASH)) section = "app"
        }
        next
    }
    eq = index(t, "=")
    if (eq == 0) next
    k = trim(substr(t, 1, eq - 1))
    v = trim(substr(t, eq + 1))
    matchkey = 0
    if (section == "app" && (k == "AppKey" || k == "\"AppKey\"" || k == SQ "AppKey" SQ)) matchkey = 1
    if (section == "") {
        nk = k
        gsub(/[ \t]/, "", nk)
        if (nk == "app.AppKey") matchkey = 1
    }
    if (!matchkey) next
    count++
    q = substr(v, 1, 1)
    if (q != "\"" && q != SQ) next
    delim = q
    triple = q q q
    if (substr(v, 1, 3) == triple) delim = triple
    val = ""
    closed = 0
    bad = 0
    i = length(delim) + 1
    while (i <= length(v)) {
        c = substr(v, i, 1)
        if (q == "\"" && c == "\\") {
            n = substr(v, i + 1, 1)
            if (n == "\"" || n == "\\") { val = val n; i += 2; continue }
            if (n == "n" || n == "t" || n == "r" || n == "b" || n == "f") { val = val " "; i += 2; continue }
            bad = 1
            break
        }
        if (substr(v, i, length(delim)) == delim) { closed = 1; i += length(delim); break }
        val = val c
        i++
    }
    if (!closed || bad) next
    rest = trim(substr(v, i))
    if (rest != "" && substr(rest, 1, 1) != HASH) next
    val = trim(val)
    if (val != "" && index(val, "CHANGE_ME") != 1) valid = 1
}
END { exit !(count == 1 && valid == 1) }
' "$cfg" >/dev/null 2>&1; then
    echo "Error: AppKey under [app] in $cfg is missing, empty, invalid, or still CHANGE_ME. Set a real AppKey before starting the app." >&2
    exit 1
fi
