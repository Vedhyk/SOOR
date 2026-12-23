#!/usr/bin/env bash
# Isolated adapter contract test. Never invoke a real mic, account or clipboard.
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" TMPDIR="$root" PATH="$root:$PATH"
cd "$(dirname "$0")"
for tool in agy pulseaudio pactl parec termux-clipboard-set; do
  printf '#!%s\nset -eu\n' "$(command -v bash)" > "$root/$tool"
  chmod 700 "$root/$tool"
done
cat >> "$root/pactl" <<'MOCK'
case "$1" in
  list) echo "0 speaker.monitor module-sles-sink.c" ;;
  load-module) echo 42 ;;
  unload-module) [[ "$2" == 42 ]]; touch "$HOME/unloaded" ;;
esac
MOCK
cat >> "$root/parec" <<'MOCK'
[[ "$PULSE_SOURCE" == soor_* ]]
[[ "$*" == "--device=$PULSE_SOURCE --raw --format=s16le --rate=16000 --channels=1" ]]
printf 'fixture'
MOCK
cat >> "$root/termux-clipboard-set" <<'MOCK'
[[ ! -e "$HOME/fail" ]] || exit 1
cat > "$HOME/clipboard"
MOCK
cat >> "$root/agy" <<'MOCK'
[[ -z "${ANTIGRAVITY_MIC:-}" ]]
[[ "$(arecord -q -t raw -f S16_LE -r 16000 -c 1)" == fixture ]]
if arecord -r 48000 2>/dev/null; then exit 1; fi
printf 'សួស្តី SOOR ២' > draft
touch "$HOME/fail"
if "$EDITOR" draft; then exit 1; fi
[[ -s draft ]]
rm "$HOME/fail"
"$EDITOR" draft
[[ ! -s draft && "$(cat "$HOME/clipboard")" == 'សួស្តី SOOR ២' ]]
rm draft
MOCK
ANTIGRAVITY_MIC=unused bash soor-termux-draft.sh
[[ -f "$root/unloaded" ]]
echo 'PASS: PCM arguments, format rejection, Khmer clipboard, failure retention, cleanup'
