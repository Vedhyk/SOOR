# Soor Mobile AGY Relay — 0-to-100 Release Runbook

Connect the iOS and Android Soor keyboards directly to your desktop `SoorDraft` + `agy` CLI over a zero-storage Cloudflare Worker relay — no Tailscale, port forwarding, or shared API keys required.

## Architecture

```mermaid
flowchart LR
  Phone["Phone Keyboard (iOS / Android)"] <-->|WSS PCM + JSON| Relay["Cloudflare Worker Relay (site/agy-relay-worker.ts)"]
  Relay <-->|WSS PCM + JSON| Bridge["Desktop Bridge (scripts/soor-agy-mic-bridge.mjs)"]
  Bridge <-->|"TCP ANTIGRAVITY_MIC=127.0.0.1:24713"| Draft["SoorDraft / agy CLI (Khmer cleanup)"]
```

- **Phone Keyboard (`AgyRelayClient`)** streams 16 kHz PCM frames and control messages (`start`, `stop`, `cancel`) over WebSocket to `/v1/relay?role=mobile`.
- **Cloudflare Worker Relay (`site/agy-relay-worker.ts`)** authenticates both sides with a room token derived from `AGY_RELAY_SECRET` and forwards frames in memory through an `AgyRelayRoom` Durable Object.
- **Desktop Bridge (`scripts/soor-agy-mic-bridge.mjs`)** connects to `/v1/relay?role=desktop` and pipes audio/control frames to the local `SoorDraft` socket at `ANTIGRAVITY_MIC=127.0.0.1:24713`.
- **`SoorDraft` / `agy` CLI** runs transcription and Khmer cleanup locally using the user's own signed-in `agy` session.

## Step 1: Deploy Cloudflare Worker & Set Secret

From `site/`:

```sh
# 1. Authenticate Wrangler once
npx wrangler login

# 2. Set a strong secret (>= 16 chars; e.g., 32+ random bytes)
openssl rand -hex 32 | npx wrangler secret put AGY_RELAY_SECRET --config wrangler.agy-relay.jsonc

# 3. Deploy production worker
npx wrangler deploy --config wrangler.agy-relay.jsonc
```

Optional staging deploy:

```sh
openssl rand -hex 32 | npx wrangler secret put AGY_RELAY_SECRET --config wrangler.agy-relay.jsonc --env staging
npx wrangler deploy --config wrangler.agy-relay.jsonc --env staging
```

Verify health:

```sh
curl -sS https://soor-agy-relay.<your-subdomain>.workers.dev/health
# Expected: {"ok":true,"service":"soor-agy-relay"}
```

## Step 2: Rebuild `SoorDraft` & Run the Desktop Bridge

1. Rebuild `SoorDraft` on macOS:

   ```sh
   ./tools/soor-draft/build-mac.sh
   ```

2. Mint pairing credentials once (Step 3 below) or pass your existing `account` and `token`.

3. Start the desktop bridge pointing at your deployed relay and local `SoorDraft` mic port:

   ```sh
   export ANTIGRAVITY_MIC=127.0.0.1:24713
   node scripts/soor-agy-mic-bridge.mjs \
     --relay "wss://soor-agy-relay.<your-subdomain>.workers.dev/v1/relay?account=<ACCOUNT>&role=desktop&token=<TOKEN>"
   ```

   Keep this running (or supervise it as a LaunchAgent / login item) whenever you want mobile dictation routed through your desktop.

### Option 2B: PC-Free Standalone Cloud Node (Oracle Cloud Always Free ARM64, \$0/mo)

To use SOOR dictation and `agy` on your phone 24/7 with **zero dependency on your Mac/PC**, deploy the headless node to an Oracle Cloud Always Free ARM64 VM (`ap-singapore-1`) using [deploy/oracle-arm/README.md](../deploy/oracle-arm/README.md):

```sh
# 1. Install and sign in directly using your phone browser
curl -fsSL https://antigravity.google/cli/install.sh | bash
export PATH="$HOME/.local/bin:$PATH"
agy login --no-browser

# 2. One-command setup: SOOR 24/7 bridge + optional official Remote Control PWA
RELAY_URL="wss://soor-agy-relay.<your-subdomain>.workers.dev/v1/relay?account=<ACCOUNT>&role=desktop&token=<TOKEN>" \
ENABLE_REMOTE_CONTROL=1 \
  sudo -E bash deploy/oracle-arm/setup.sh
```

> `agy` persists auth, settings, logs, and state under `~/.gemini/antigravity-cli/` (not `~/.config/agy`). `deploy/oracle-arm/soor-agy-bridge.service` grants write access to `/home/ubuntu/.gemini`, and `scripts/soor-agy-mic-bridge.mjs` backs off `30s` on exit code `3` (`signin_required` / missing binary) to prevent restart loops.

## Step 3: Pair iOS & Android with One `POST /v1/pair` Response

Generate a fresh room ID and derived token (never returns `AGY_RELAY_SECRET`):

```sh
curl -sS -X POST https://soor-agy-relay.<your-subdomain>.workers.dev/v1/pair \
  -H "Content-Type: application/json" \
  -d '{}' | jq .
```

To re-derive credentials for an existing valid account ID (8–64 chars of `[a-zA-Z0-9_-]`):

```sh
curl -sS -X POST https://soor-agy-relay.<your-subdomain>.workers.dev/v1/pair \
  -H "Content-Type: application/json" \
  -d '{"account":"acct_your_existing_id"}' | jq .
```

Example response:

```json
{
  "ok": true,
  "account": "acct_9f2c...d4a1",
  "token": "6b8e...03f9",
  "desktopUrl": "wss://soor-agy-relay.<subdomain>.workers.dev/v1/relay?account=acct_...&role=desktop&token=...",
  "mobileUrl": "wss://soor-agy-relay.<subdomain>.workers.dev/v1/relay?account=acct_...&role=mobile&token=..."
}
```

Enter the same values on both platforms (no Tailscale needed):

- **iOS (`AgyRelaySettingsSection`)**: Paste the relay URL / `mobileUrl` (or base URL + `account` + `token`) and enable the AGY relay toggle.
- **Android (`AgyRelaySettings`)**: Paste the relay URL / `mobileUrl` (or base URL + `account` + `token`) and enable the AGY relay toggle.
- **Desktop bridge**: Use `desktopUrl` from the exact same response.

## Step 4: Test Checklist

Run all checks on a real phone over **4G/5G** (Wi-Fi off):

- [ ] **Khmer dictation**: Hold/tap mic on phone keyboard, speak Khmer, confirm live text appears and final cleaned Khmer text commits cleanly.
- [ ] **English + mixed dictation**: Dictate English and Khmer-English code-switched phrases; verify punctuation and casing.
- [ ] **PC offline fallback**: Stop `scripts/soor-agy-mic-bridge.mjs`; confirm the relay reports `status: "desktop_offline"` and the phone falls back gracefully to the downloadable local on-device model.
- [ ] **`signin_required` prompt**: Sign out of `agy` on the desktop (or trigger an unauthenticated state); confirm the relay forwards `status: "signin_required"` and the phone prompts the user to sign in on desktop.
- [ ] **Cancel & reconnect**: Cancel mid-utterance and toggle airplane mode briefly; verify clean recovery with no stuck `recording` state.
- [ ] **Automated protocol tests**: Run `cd site && bun test agy-relay.test.ts` and confirm all tests pass.

## Step 5: Privacy & Public Release Guarantees

- **Zero audio or transcript storage on the relay**: `AgyRelayRoom` forwards binary PCM frames and JSON control messages strictly in memory between the paired `desktop` and `mobile` sockets. Nothing is persisted to Durable Object storage, R2, KV, or D1, and `invocation_logs` is disabled in `site/wrangler.agy-relay.jsonc`.
- **No secret exposure**: `POST /v1/pair` returns only a SHA-256 room token derived from `soor-agy-relay:v1:${account}:${secret}` with `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, and `Referrer-Policy: no-referrer`. `AGY_RELAY_SECRET` never leaves the Worker.
- **Per-user personal `agy` auth**: All transcription cleanup runs on the user's own desktop via their own authenticated `agy` CLI session. The relay host never holds, sees, or shares user `agy` credentials.
- **Fail-closed configuration**: If `AGY_RELAY_SECRET` is missing or shorter than 16 characters, `/v1/pair` returns HTTP `503` and `/v1/relay` rejects every upgrade with HTTP `401`.

## 50-Tester Beta Readiness Matrix

| Platform | Status | Transport | Khmer Prediction | Notes |
| --- | --- | --- | --- | --- |
| **macOS** | Ready | `ANTIGRAVITY_MIC` TCP (`127.0.0.1:24713`) + `SoorDraft` | `km.freq.tsv` (17,910 words, MIT) | Primary reference desktop; bridge uses jittered exponential backoff (1s → 30s cap). PC must stay online for AGY CLI mode. |
| **Windows** | Needs Device/CI Test | `ANTIGRAVITY_MIC` TCP (`$env:ANTIGRAVITY_MIC="127.0.0.1:24713"; agy`) | `km.freq.tsv` (17,910 words, MIT) | Omit `--soor-draft` when running the Node bridge; verify PowerShell launch hint and firewall prompt on real Windows machines. |
| **Linux** | Needs Device/CI Test | `ANTIGRAVITY_MIC` TCP (`ANTIGRAVITY_MIC=127.0.0.1:24713 agy`) | `km.freq.tsv` (17,910 words, MIT) | Omit `--soor-draft` when running the Node bridge; verify Node 22+ and `agy` CLI connectivity across target distros. |
| **Oracle ARM64 (PC-Free)** | Ready (Pending VM Deploy) | `ANTIGRAVITY_MIC` TCP + headless `soor-agy-pty.py` + `agy remote-control` | `km.freq.tsv` (17,910 words, MIT) | 24/7 standalone **\$0/mo** node (`deploy/oracle-arm/setup.sh`); requires writable `~/.gemini`. Works on iPhone & Android even when Mac/PC is off. |
| **iPhone** | Needs Device/CI Test | WSS `/v1/relay?role=mobile` → desktop or Oracle ARM64 `ANTIGRAVITY_MIC` | `km.freq.tsv` (17,910 words, MIT) | Validate on 4G/5G over cellular; falls back to local on-device model when node is offline. `/v1/pair` is rate-limited to `20 req/min/IP`. |
| **iPad** | Needs Device/CI Test | WSS `/v1/relay?role=mobile` → desktop or Oracle ARM64 `ANTIGRAVITY_MIC` | `km.freq.tsv` (17,910 words, MIT) | Same iOS `AgyRelayClient` build as iPhone; confirm split-view/floating keyboard layout and offline local fallback on hardware. |
| **Android** | Known Limitation | WSS `/v1/relay?role=mobile` → desktop or Oracle ARM64 `ANTIGRAVITY_MIC` | `km.freq.tsv` (17,910 words, MIT) | Uses Oracle ARM64 node or desktop for AGY CLI mode; local fallback model covers offline use. Verify `AgyRelaySettings` pairing and reconnect on diverse OEM Android builds. |

## Before Inviting 50 Testers

- [ ] **Per-user room pairing**: Issue a unique `account` + `token` pair via `POST /v1/pair` for each tester so rooms never collide or share audio.
- [ ] **Rotate any test tokens**: Replace any tokens created during internal testing and ensure `AGY_RELAY_SECRET` is freshly generated (32+ random bytes).
- [ ] **Monitor Cloudflare Worker logs**: Watch for HTTP `429` bursts against the `20 req/min/IP` `/v1/pair` rate limit, `401`/`503` auth errors, and Durable Object reconnect patterns (`npx wrangler tail --config site/wrangler.agy-relay.jsonc`).

