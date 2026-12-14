#!/bin/bash
# One-time install of the GitHub Actions runner that deploys this repo on this Mac.
#
# Usage (Docker Desktop open, from the repo root):
#   RUNNER_TOKEN='…' infra/scripts/install-mac-runner.sh
#
# Token: GitHub → Settings → Actions → Runners → New self-hosted runner
#        → macOS → ARM64. Do not use an x64 token. It expires in about an hour.
# The token is only passed to config.sh. It is not written to disk or to the repo.
#
# Installs under ~/actions-runner (override with RUNNER_HOME) and starts a
# LaunchAgent as the desktop user, so the runner can use the Docker socket.
# A later push to main is deployed by .github/workflows/deploy-mac.yml.

set -euo pipefail

REPO_URL="https://github.com/cedrickcuencaalegsao/crm_wiseworkspace"
# actions/runner v2.339.0, checksum from that release's "SHA-256 Checksums" notes.
RUNNER_VERSION="2.339.0"
RUNNER_SHA256="663c02b9a236af59c56083952e19e0e8a92db6118f6dd6bb57f65bb40085d1a0"
TARBALL="actions-runner-osx-arm64-${RUNNER_VERSION}.tar.gz"
URL="https://github.com/actions/runner/releases/download/v${RUNNER_VERSION}/${TARBALL}"

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
  echo "This installer is for an Apple Silicon Mac only (got $(uname -s) $(uname -m))." >&2
  exit 1
fi

if [ "$(id -u)" -eq 0 ]; then
  echo "Run this as the desktop user, not root, so the runner can use the Docker Desktop socket." >&2
  exit 1
fi

DEST="${RUNNER_HOME:-$HOME/actions-runner}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
case "$DEST" in
  "$REPO_ROOT"|"$REPO_ROOT"/*)
    echo "Refusing to install the runner inside the git repo ($DEST)." >&2
    exit 1
    ;;
esac

if [ "${RUNNER_TOKEN:-}" = "paste-the-arm64-token" ]; then
  echo "RUNNER_TOKEN is still the example text. Copy the ARM64 token from the GitHub runner page." >&2
  exit 1
fi

mkdir -p "$DEST"
cd "$DEST"

if [ ! -x ./config.sh ]; then
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  echo "Downloading $TARBALL"
  curl -fsSL -o "$tmp/$TARBALL" -L "$URL"
  (
    cd "$tmp"
    echo "${RUNNER_SHA256}  ${TARBALL}" | shasum -a 256 -c -
  )
  tar xzf "$tmp/$TARBALL" -C "$DEST"
  rm -rf "$tmp"
  trap - EXIT
fi

# A token always re-registers. GitHub drops runners that have been offline,
# and the local .runner file can outlive that registration.
if [ -n "${RUNNER_TOKEN:-}" ]; then
  if [ -f .service ]; then
    ./svc.sh stop || true
    rm -f "$(cat .service)" .service
  fi
  ./config.sh --unattended \
    --url "$REPO_URL" \
    --token "$RUNNER_TOKEN" \
    --name mac-local \
    --labels mac-local \
    --replace
  unset RUNNER_TOKEN
elif [ ! -f .runner ]; then
  echo "Set RUNNER_TOKEN from the GitHub runner page (macOS, ARM64). It expires in about an hour." >&2
  exit 1
else
  echo "Runner already registered in $DEST; leaving the existing registration in place."
fi

# svc.sh status exits 0 even when the agent is missing, and svc.sh start
# fails if launchctl already has the agent loaded. Key off the files it writes.
if [ ! -f .service ]; then
  ./svc.sh install
fi
plist="$(cat .service)"
svc_name="$(basename "$plist" .plist)"
if launchctl list | grep -F -q "$svc_name"; then
  echo "LaunchAgent already started ($svc_name)"
else
  ./svc.sh start
fi
./svc.sh status

echo "Runner is listening. A push to main deploys with: make init && make run"
