#!/bin/sh
# Install the local Soor build under the current user's XDG directories.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
bin="$HOME/.local/bin/soor"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$data/applications/com.soor.app.desktop"
case "${1:-install}" in
  uninstall)
    if [ -f "$entry" ] && grep -q '^X-Soor-Local=true$' "$entry"; then
      rm -f "$entry" "$bin"
    fi
    exit 0 ;;
  install) ;;
  *) echo "Usage: $0 [install|uninstall]" >&2; exit 1 ;;
esac
if [ -e "$bin" ] && ! grep -qs '^X-Soor-Local=true$' "$entry"; then
  echo "A different installation owns $bin" >&2
  exit 1
fi
cargo build --locked --release --bin soor --manifest-path "$root/Cargo.toml"
install -Dm755 "${CARGO_TARGET_DIR:-$root/target}/release/soor" "$bin"
mkdir -p "$data/applications"
awk -v bin="$bin" '{gsub(/@HEX_BIN@/, "\"" bin "\"");print} /^\[Desktop Entry\]$/ {print "X-Soor-Local=true"}' \
  "$root/packaging/com.soor.app.desktop" >"$entry"
