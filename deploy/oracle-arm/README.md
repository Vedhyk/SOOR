# SOOR Signature on a private Linux server

## Automatic setup for one user

Use a dedicated non-root Ubuntu account with systemd user services, Node 22+, Python 3, curl and permission to enable lingering. From the repository root run

```sh
bash deploy/oracle-arm/standalone.sh
```

The installer enables the user service to survive logout, downloads the official Google CLI if missing, and prompts for Google authorization when needed. It checks the bridge, requests a fresh room on the SOOR relay on first use and restarts the service. Running it again preserves pairing. Do not run the legacy bridge on the same port.

Privately transfer the URL in ~/.local/share/soor-signature/pair/mobile to SOOR Signature once. Disable Gemini SMART when using Signature. Use the SOOR keyboard microphone in a supported text field. On iOS enable keyboard Full Access and start the SOOR microphone session in the app if prompted. No Antigravity app is needed on the phone.

Audio travels over the relay to the server and Google. Treat both pairing files as secrets. Do not share one Google session across customers. Hosting cost, CLI availability and Google quotas depend on the deployment. This integration depends on CLI behavior and can break after updates.

Check with `systemctl --user status soor-signature` and look for “Connected to SOOR AGY relay” in `journalctl --user -u soor-signature`. Test dictation before relying on it. Stop with `systemctl --user disable --now soor-signature`. This leaves credentials and the account's lingering setting intact.

For a temporary pairing and simulated microphone test only, run `bash deploy/oracle-arm/standalone.sh --check`. It does not install anything or verify live Google transcription.

## Alternative system-wide installation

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
