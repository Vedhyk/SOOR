#!/bin/sh
set -eu

# Captures the draft file passed by `agy` (on Ctrl+G) into SOOR_DRAFT_PIPE
# and truncates the file so the CLI prompt returns empty and ready for reuse.
if [ $# -lt 1 ]; then
    exit 1
fi

DRAFT_FILE="$1"

if [ -n "${SOOR_DRAFT_PIPE:-}" ]; then
    [ -p "$SOOR_DRAFT_PIPE" ] || exit 1
    { cat "$DRAFT_FILE" && printf '\0'; } > "$SOOR_DRAFT_PIPE"
    : > "$DRAFT_FILE"
else
    exit 1
fi
