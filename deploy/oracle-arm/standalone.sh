#!/usr/bin/env bash
# Run under a dedicated unprivileged Linux account, one Google identity per host.
set -euo pipefail
umask 077
root="$(cd "$(dirname "$0")/../.." && pwd)"
dir="$HOME/.local/share/soor-signature"
unit="$HOME/.config/systemd/user/soor-signature.service"
export PATH="$HOME/.local/bin:$PATH"

pair() {
  node --input-type=module - "$1" <<'JS'
import { writeFileSync, renameSync, rmSync, mkdtempSync } from "node:fs";
const dir = process.argv[2];
const host = "soor-agy-relay.soor-kh.workers.dev";
const res = await fetch("https://" + host + "/v1/pair", {
  method: "POST", body: "{}", redirect: "error", signal: AbortSignal.timeout(15000)
});
if (!res.ok) throw Error("Pairing failed (HTTP " + res.status + ")");
const data = await res.json();
const tmp = mkdtempSync(dir + "/.pair-");
try {
  for (const role of ["desktop", "mobile"]) {
    const raw = data[role + "Url"];
    if (typeof raw !== "string" || !URL.canParse(raw)) throw Error("Missing relay URL");
    const u = new URL(raw);
    if (u.origin !== "wss://" + host || u.username || u.password || u.pathname !== "/v1/relay" ||
        u.searchParams.get("role") !== role || !data.account || !data.token ||
        u.searchParams.get("account") !== data.account || u.searchParams.get("token") !== data.token)
      throw Error("Invalid relay credentials");
    writeFileSync(tmp + "/" + role, raw + "\n", {mode: 0o600});
  }
  renameSync(tmp, dir + "/pair");
} finally { rmSync(tmp, {recursive:true, force:true}); }
JS
}

if [[ ${1:-} == --check ]]; then
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  node "$root/scripts/soor-agy-mic-bridge.mjs" --selftest
  pair "$tmp"
  echo "Relay pairing verified. Temporary links discarded."
  exit
fi
[[ $(uname -s) == Linux && $EUID != 0 ]] || { echo "Use a non-root Linux account."; exit 1; }
for bin in node python3 systemctl loginctl; do command -v "$bin" >/dev/null || exit 1; done
node -e 'if (+process.versions.node.split(".")[0] < 22) throw Error("Requires Node 22+")'
systemctl --user show-environment >/dev/null
if [[ $(loginctl show-user "$USER" -p Linger --value) != yes ]]; then
  loginctl enable-linger "$USER"
fi
if ! command -v agy >/dev/null; then
  curl --proto '=https' --proto-redir '=https' -fsSL https://antigravity.google/cli/install.sh | bash
fi
agy login --status >/dev/null 2>&1 || agy login --no-browser
agy login --status >/dev/null
mkdir -p "$dir" "$(dirname "$unit")"
chmod 700 "$dir"
install -m 700 "$root/scripts/"soor-agy-{mic-bridge.mjs,pty.py,editor.sh} "$dir/"
node "$dir/soor-agy-mic-bridge.mjs" --selftest
if [[ ! -d "$dir/pair" ]]; then pair "$dir"; fi
test -s "$dir/pair/desktop" && test -s "$dir/pair/mobile" || exit 1
cat > "$unit" <<EOF
[Unit]
Description=SOOR Signature voice relay
[Service]
WorkingDirectory=%h/.local/share/soor-signature
Environment="PATH=$(dirname "$(command -v node)"):$(dirname "$(command -v agy)"):/usr/local/bin:/usr/bin:/bin"
ExecStart="$(command -v node)" soor-agy-mic-bridge.mjs --headless-agy --relay-file pair/desktop
Restart=always
RestartSec=5
UMask=0077
NoNewPrivileges=yes
[Install]
WantedBy=default.target
EOF
systemctl --user daemon-reload
systemctl --user enable soor-signature.service
systemctl --user restart soor-signature.service
systemctl --user is-active --quiet soor-signature.service
echo "Service started. Private phone pairing URL saved in $dir/pair/mobile"
