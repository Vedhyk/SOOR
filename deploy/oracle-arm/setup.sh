#!/usr/bin/env bash
# Standalone PC-free setup for SOOR + Antigravity CLI on Ubuntu ARM64
# (Oracle Cloud Always Free, ap-singapore-1).
#
# Usage:
#   RELAY_URL="wss://soor-agy-relay.soor-kh.workers.dev/v1/relay?role=desktop&account=<id>&token=<tok>" \
#     sudo -E bash deploy/oracle-arm/setup.sh
#
# Optional env vars:
#   MIC_PORT=24713              Loopback port for ANTIGRAVITY_MIC
#   ENABLE_REMOTE_CONTROL=1     Set to 1 to also start `agy remote-control start`
#   SERVICE_USER=ubuntu         Non-root Linux user running the bridge
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
SERVICE_USER="${SERVICE_USER:-ubuntu}"
SERVICE_HOME="$(eval echo "~$SERVICE_USER")"
MIC_PORT="${MIC_PORT:-24713}"
INSTALL_DIR="/opt/soor/scripts"
ENV_FILE="/etc/soor-agy-bridge.env"
SERVICE_FILE="/etc/systemd/system/soor-agy-bridge.service"

if [ "$(uname -s)" != "Linux" ] || ! command -v systemctl >/dev/null 2>&1; then
  echo "ERROR: deploy/oracle-arm/setup.sh is for Ubuntu Linux ARM64 (systemd) VMs only." >&2
  echo "On macOS, run directly without sudo:" >&2
  echo "  agy remote-control start" >&2
  echo "Or pair & run the bridge:" >&2
  echo "  node scripts/soor-agy-mic-bridge.mjs --relay \"wss://soor-agy-relay.soor-kh.workers.dev/v1/relay?role=desktop&account=<REAL_ID>&token=<REAL_TOKEN>\"" >&2
  exit 1
fi

if [ "${EUID:-$(id -u)}" -ne 0 ]; then
  echo "ERROR: Please run with sudo -E bash deploy/oracle-arm/setup.sh" >&2
  exit 1
fi

if ! id "$SERVICE_USER" >/dev/null 2>&1; then
  echo "ERROR: Linux user '$SERVICE_USER' does not exist. Set SERVICE_USER=<your-user>." >&2
  exit 1
fi

if [ -n "${RELAY_URL:-}" ] && { [[ "$RELAY_URL" == *"<id>"* ]] || [[ "$RELAY_URL" == *"<tok>"* ]]; }; then
  echo "ERROR: Replace placeholder <id>/<tok> with real values from POST /v1/pair." >&2
  exit 1
fi

echo "==> Checking prerequisites (node 22+, python3, agy)..."
if ! command -v node >/dev/null 2>&1; then
  echo "ERROR: node is missing. Install Node.js 22+ first." >&2
  exit 1
fi
NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]')"
if [ "$NODE_MAJOR" -lt 22 ]; then
  echo "ERROR: Node.js 22+ is required (found v$(node -v))." >&2
  exit 1
fi
if ! command -v python3 >/dev/null 2>&1; then
  echo "ERROR: python3 is missing. Install python3 first." >&2
  exit 1
fi

AGY_BIN="$(su - "$SERVICE_USER" -c 'command -v agy || true')"
if [ -z "$AGY_BIN" ] && [ -x "$SERVICE_HOME/.local/bin/agy" ]; then
  AGY_BIN="$SERVICE_HOME/.local/bin/agy"
fi
if [ -z "$AGY_BIN" ]; then
  echo "ERROR: agy binary not found for user '$SERVICE_USER'." >&2
  echo "Install it as $SERVICE_USER first:" >&2
  echo "  curl -fsSL https://antigravity.google/cli/install.sh | bash" >&2
  echo "  agy login --no-browser" >&2
  exit 1
fi
echo "    node: $(node -v)"
echo "    python3: $(python3 --version)"
echo "    agy: $AGY_BIN ($(su - "$SERVICE_USER" -c "$AGY_BIN --version" 2>/dev/null || echo 'installed'))"

echo "==> Ensuring $SERVICE_HOME/.gemini exists and is writable by $SERVICE_USER..."
mkdir -p "$SERVICE_HOME/.gemini" "$SERVICE_HOME/.config"
chown "$SERVICE_USER:$SERVICE_USER" "$SERVICE_HOME/.gemini" "$SERVICE_HOME/.config"

echo "==> Installing SOOR bridge scripts to $INSTALL_DIR..."
mkdir -p "$INSTALL_DIR"
cp "$REPO_ROOT/scripts/soor-agy-mic-bridge.mjs" \
   "$REPO_ROOT/scripts/soor-agy-pty.py" \
   "$REPO_ROOT/scripts/soor-agy-editor.sh" \
   "$INSTALL_DIR/"
chmod 755 "$INSTALL_DIR/soor-agy-pty.py" "$INSTALL_DIR/soor-agy-editor.sh"
chmod 644 "$INSTALL_DIR/soor-agy-mic-bridge.mjs"

echo "==> Running local bridge selftest..."
node "$INSTALL_DIR/soor-agy-mic-bridge.mjs" --selftest

if [ -n "${RELAY_URL:-}" ]; then
  echo "==> Writing $ENV_FILE (mode 0600)..."
  umask 077
  cat > "$ENV_FILE" <<EOF
MIC_PORT=$MIC_PORT
RELAY_URL=$RELAY_URL
EOF
  chmod 600 "$ENV_FILE"
elif [ ! -f "$ENV_FILE" ]; then
  echo "WARNING: RELAY_URL not set and $ENV_FILE does not exist yet." >&2
  echo "Create $ENV_FILE (mode 0600) before starting soor-agy-bridge." >&2
fi

echo "==> Installing systemd unit $SERVICE_FILE..."
sed "s|User=ubuntu|User=$SERVICE_USER|g; s|/home/ubuntu|$SERVICE_HOME|g" \
  "$SCRIPT_DIR/soor-agy-bridge.service" > "$SERVICE_FILE"
chmod 644 "$SERVICE_FILE"
systemctl daemon-reload

if [ -f "$ENV_FILE" ]; then
  systemctl enable --now soor-agy-bridge
  echo "==> Service started: soor-agy-bridge"
  systemctl --no-pager --lines=5 status soor-agy-bridge || true
fi

if [ "${ENABLE_REMOTE_CONTROL:-0}" = "1" ]; then
  echo "==> Enabling Antigravity Remote Control daemon for $SERVICE_USER..."
  su - "$SERVICE_USER" -c "$AGY_BIN remote-control start"
  su - "$SERVICE_USER" -c "$AGY_BIN remote-control status" || true
  echo "    Open https://antigravity.google on your phone (Add to Home Screen as PWA)."
fi

echo "==> Done. Check logs with: sudo journalctl -u soor-agy-bridge -f"
