# SOOR Standalone PC-Free `agy` Node (Oracle Cloud Always Free ARM — Singapore)

Runs a **100% standalone** `agy` CLI node 24/7 on an Always Free ARM64 VM (`ap-singapore-1`) with **zero dependency on your Mac/PC** and **\$0 API cost**.

One VM powers **both** mobile experiences at the same time:
1. **SOOR Voice Dictation 24/7** (`soor-agy-bridge.service` over `soor-agy-relay`) — dictate Khmer + English from iPhone/Android even when your computer is off.
2. **Official `agy` Mobile Dashboard** (`agy remote-control start` → `https://antigravity.google` PWA) — chat, monitor tasks, approve actions, and receive push notifications on your phone.

> **Important path note:** `agy` stores auth, settings, conversations, and logs under `~/.gemini/antigravity-cli/` (not `~/.config/agy`). Both `soor-agy-bridge.service` and `Dockerfile` mount/allow write access to `~/.gemini`.

## 1. Prerequisites on Ubuntu ARM64

- Node.js 22+ (`node -v`) — provides global `WebSocket`
- Python 3 (`python3 --version`) — stdlib `pty` only, zero pip packages
- Install and authenticate `agy` directly using your phone's browser:
  ```bash
  curl -fsSL https://antigravity.google/cli/install.sh | bash
  export PATH="$HOME/.local/bin:$PATH"
  agy login --no-browser
  ```

## 2. One-Command Setup (Recommended)

```bash
RELAY_URL="wss://soor-agy-relay.soor-kh.workers.dev/v1/relay?role=desktop&account=<id>&token=<tok>" \
ENABLE_REMOTE_CONTROL=1 \
  sudo -E bash deploy/oracle-arm/setup.sh
```

`setup.sh` verifies prerequisites, ensures `~/.gemini` is writable, installs scripts into `/opt/soor/scripts/`, runs `--selftest`, writes `/etc/soor-agy-bridge.env` (`0600`), enables `soor-agy-bridge.service`, and optionally starts `agy remote-control start`.

## 3. Manual Setup (Alternative)

```bash
sudo mkdir -p /opt/soor/scripts
sudo cp scripts/soor-agy-mic-bridge.mjs scripts/soor-agy-pty.py scripts/soor-agy-editor.sh /opt/soor/scripts/
sudo chmod 755 /opt/soor/scripts/soor-agy-pty.py /opt/soor/scripts/soor-agy-editor.sh
node /opt/soor/scripts/soor-agy-mic-bridge.mjs --selftest
```

Create `/etc/soor-agy-bridge.env` (mode `0600`), then enable the service:

```bash
sudo cp deploy/oracle-arm/soor-agy-bridge.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now soor-agy-bridge
sudo journalctl -u soor-agy-bridge -f
```

## 4. Verify Both Mobile Paths

- **SOOR Dictation:** `sudo systemctl status soor-agy-bridge` (note: if `agy` needs sign-in, bridge backs off `30s` instead of hammering restarts every `1.5s`).
- **Official Remote Control:** `agy remote-control status` → open `https://antigravity.google` on iPhone/Android and tap **Add to Home Screen**.
