#!/bin/bash
# Session-only prompt editor. No change to Antigravity or SOOR preferences.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
command -v agy >/dev/null || { echo "Install Antigravity CLI first."; exit 1; }
work=$(mktemp -d /tmp/soor-draft.XXXXXXXX)
trap 'rm -f "$work/normalize" "$work/editor"; rmdir "$work"' EXIT
rustc --edition=2021 editor.rs -o "$work/normalize"
cat > "$work/editor" <<'EDITOR'
#!/bin/bash
set -eu
"$(dirname "$0")/normalize" "$1"
LANG=en_US.UTF-8 /usr/bin/pbcopy < "$1"
EDITOR
chmod 700 "$work/editor"
export EDITOR="$work/editor"
if [[ "${1:-}" == --self-test ]]; then
    # Substitute a comparison for the clipboard sink. No CLI or audio session.
    sed -i '' 's|/usr/bin/pbcopy|/usr/bin/cmp - "$SOOR_EXPECTED"|' "$EDITOR"
    export SOOR_EXPECTED="$work/expected"
    trap 'rm -f "$work/normalize" "$work/editor" "$work/draft" "$work/expected"; rmdir "$work"' EXIT
    printf 'ក្មេងSOORស្ត្រី  100%%។\nបាទ' > "$work/draft"
    printf 'ក្មេង SOOR ស្ត្រី 100%%។\nបាទ' > "$SOOR_EXPECTED"
    "$EDITOR" "$work/draft"
    cmp "$work/draft" "$SOOR_EXPECTED"
    : > "$work/draft"
    if "$EDITOR" "$work/draft" 2>/dev/null; then exit 1; fi
    echo "Draft normalization, copy sink and empty draft checks passed."
    exit 0
fi
echo "Google processes voice online. Check your plan before recording."
echo "Start with an empty prompt. F5 starts and stops. Ctrl+G formats and copies the entire draft. Do not press Enter to submit."
agy --settings "{\"editor\":\"$EDITOR\"}"
