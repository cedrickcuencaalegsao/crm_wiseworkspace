#!/bin/sh
# Used by "make init": if config.toml has no [mail] section, append the placeholder
# Mailtrap section from config.example.toml. Existing [mail] settings are never changed.
# The placeholders stay CHANGE_ME so a developer can edit them.
# Writes through a symlink (never replaces it) and never prints secrets.
set -u
cfg="${1:-config.toml}"

if [ -L "$cfg" ] && [ ! -e "$cfg" ]; then
    echo "Error: $cfg is a broken symlink; cannot add [mail]." >&2
    exit 1
fi
if [ ! -f "$cfg" ] || [ ! -r "$cfg" ] || [ ! -w "$cfg" ]; then
    echo "Error: $cfg is missing or not writable; cannot add [mail]." >&2
    exit 1
fi

if grep -Eq '^[[:space:]]*\[mail\][[:space:]]*(#.*)?$' "$cfg"; then
    exit 0
fi

dir="$(dirname "$cfg")"
tmp="$(mktemp "$dir/.mailcfg.XXXXXX")" || { echo "Error: could not create a temporary file next to $cfg." >&2; exit 1; }
trap 'rm -f "$tmp"' EXIT INT TERM

cat "$cfg" > "$tmp" || { echo "Error: could not read $cfg." >&2; exit 1; }

# Keep a blank line before the new section when the file does not already end with one.
if [ -s "$tmp" ]; then
    last="$(tail -c 1 "$tmp" | od -An -tx1 | tr -d ' \n')"
    if [ "$last" != "0a" ]; then
        printf '\n' >> "$tmp"
    fi
    printf '\n' >> "$tmp"
fi

cat >> "$tmp" << 'MAIL'
# Mailtrap SMTP (used by the mail worker). Leave this section out to disable email.
# Edit the CHANGE_ME values before email can be sent.
[mail]
smtp_host = "sandbox.smtp.mailtrap.io" # Mailtrap Email Sandbox; a host without "sandbox" is only allowed when app.env = "production"
smtp_port = 2525                       # 465 = implicit TLS; 25, 587 or 2525 = STARTTLS
smtp_username = "CHANGE_ME"            # Mailtrap SMTP username; never commit the real value
smtp_password = "CHANGE_ME"            # Mailtrap SMTP password; never commit the real value
from_email = "noreply@yourdomain.com"
from_name = "Wise Workspace"
MAIL

cat "$tmp" > "$cfg" || { echo "Error: could not write $cfg." >&2; exit 1; }
echo "Added [mail] section to $cfg with placeholder values. Edit smtp_username, smtp_password, and from_email."
