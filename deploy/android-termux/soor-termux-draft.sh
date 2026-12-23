#!/usr/bin/env bash
# Experimental, foreground-only Termux session. No changes to installed agy or shell profile.
set -euo pipefail
umask 077
export PATH="$HOME/.local/bin:$PATH"
for tool in agy pulseaudio pactl parec termux-clipboard-set; do
  command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
work=$(mktemp -d "${TMPDIR:?Run in Termux}/soor.XXXXXXXX")
module=
cleanup() {
  if [[ -n "$module" ]]; then pactl unload-module "$module" || true; fi
  rm -f "$work/arecord" "$work/copy-draft"
  rmdir "$work" || true
}
trap cleanup EXIT
unset ANTIGRAVITY_MIC PULSE_SERVER PULSE_SOURCE
pulseaudio --check || pulseaudio --start
# Reuse an existing OpenSL input if available. Never select the output monitor.
source_name=$(pactl list short sources | awk '$3 ~ /^module-sles-source/ {print $2; exit}')
if [[ -z "$source_name" ]]; then
  source_name="soor_$$"
  module=$(pactl load-module module-sles-source "source_name=$source_name")
fi
export PULSE_SOURCE="$source_name"
# Only this CLI session sees the adapter. Refuse incompatible recorder formats.
printf '#!%s\n' "$(command -v bash)" > "$work/arecord"
cat >> "$work/arecord" <<'REC'
set -eu
while (($#)); do
  case "$1" in
    -q|--quiet|-|"-fS16_LE"|"-r16000"|"-c1"|"-traw"|--format=S16_LE|--rate=16000|--channels=1|--file-type=raw) ;;
    -f|-r|-c|-t|--format|--rate|--channels|--file-type)
      case "$1:${2:-}" in
        -f:S16_LE|--format:S16_LE|-r:16000|--rate:16000|-c:1|--channels:1|-t:raw|--file-type:raw) shift ;;
        *) echo 'Incompatible recorder format' >&2; exit 2 ;;
      esac ;;
    *) echo 'Unsupported recorder option' >&2; exit 2 ;;
  esac
  shift
done
exec parec --device="$PULSE_SOURCE" --raw --format=s16le --rate=16000 --channels=1
REC
printf '#!%s\n' "$(command -v bash)" > "$work/copy-draft"
cat >> "$work/copy-draft" <<'COPY'
set -eu
[[ $# == 1 && -f "$1" && ! -L "$1" && -s "$1" ]] || exit 1
termux-clipboard-set < "$1"
: > "$1"
COPY
chmod 700 "$work/arecord" "$work/copy-draft"
export PATH="$work:$PATH" EDITOR="$work/copy-draft" VISUAL="$work/copy-draft"
echo 'Use /voice dictate or F5, F5 to finish, Ctrl+G to copy. Google processes dictation. Do not submit.'
cd "$work"
agy --settings "{\"editor\":\"$EDITOR\"}"
