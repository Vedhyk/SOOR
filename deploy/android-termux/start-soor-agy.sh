#!/usr/bin/env bash
# SOOR + Official Native Android/Termux `agy` CLI bridge helper.
#
# Bypasses google-antigravity/antigravity-cli#1222 ("No microphone recorder found"
# for `/voice` on native Termux) by feeding PCM audio directly over loopback TCP
# using `ANTIGRAVITY_MIC=127.0.0.1:<port>`.
#
# Usage inside Termux (Android ARM64):
#   bash deploy/android-termux/start-soor-agy.sh "wss://soor-agy-relay.soor-kh.workers.dev/v1/relay?role=desktop&account=<ID>&token=<TOK>"
set -euo pipefail

RELAY_URL="${1:-${RELAY_URL:-}}"
MIC_PORT="${MIC_PORT:-24713}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

if ! command -v node >/dev/null 2>&1; then
  echo "Installing nodejs and python in Termux..."
  pkg update -y && pkg install -y nodejs python
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "ERROR: python3 is required. Run: pkg install -y python" >&2
  exit 1
fi

if ! command -v agy >/dev/null 2>&1; then
  echo "Installing official Antigravity CLI (native Android ARM64)..."
  curl -fsSL https://antigravity.google/cli/install.sh | bash
  export PATH="$HOME/.local/bin:$PATH"
fi

if [ -z "$RELAY_URL" ]; then
  echo "ERROR: Provide RELAY_URL from POST https://soor-agy-relay.soor-kh.workers.dev/v1/pair" >&2
  echo "Example: bash deploy/android-termux/start-soor-agy.sh \"wss://.../v1/relay?role=desktop&account=...&token=...\"" >&2
  exit 1
fi

echo "==> Starting SOOR Android Termux ANTIGRAVITY_MIC bridge on 127.0.0.1:$MIC_PORT..."
echo "==> Bypasses Termux /voice recorder error (antigravity-cli#1222)"
exec node "$REPO_ROOT/scripts/soor-agy-mic-bridge.mjs" \
  --headless-agy \
  --port "$MIC_PORT" \
  --relay "$RELAY_URL"
