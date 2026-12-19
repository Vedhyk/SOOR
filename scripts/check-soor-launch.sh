#!/usr/bin/env bash
set -euo pipefail

# SOOR Phase 6 Launch Readiness Gate (non-destructive, local verification only).
# Does not deploy Workers, push commits, charge payments, or access prod secrets.

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "==> 1/7 macOS bundle identity (app/Info.plist)"
if command -v /usr/libexec/PlistBuddy >/dev/null 2>&1; then
  plist="$ROOT/app/Info.plist"
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")" = "com.soor.app" ]
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")" = "soor" ]
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleDisplayName' "$plist")" = "SOOR" ]
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' "$plist")" = "SOOR" ]
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleURLTypes:0:CFBundleURLSchemes:0' "$plist")" = "soor" ]
  echo "OK: com.soor.app / soor / SOOR"
else
  echo "SKIP: PlistBuddy not available on this OS"
fi

echo "==> 2/7 Formatting, code-shape, and diff hygiene"
cargo fmt --all -- --check
python3 scripts/code-shape.py
git diff --check

echo "==> 3/7 Rust Clippy (--locked --bin soor -D warnings)"
cargo clippy --locked --bin soor -- -D warnings

echo "==> 4/7 Rust licensing, Khmer, HUD, onboarding, and diagnostics tests"
cargo test --bin soor -- \
  license:: \
  skills::tests:: \
  quick_actions::tests:: \
  smart_cleanup::khmer:: \
  bilingual_audio::khmer_sentence_planner \
  mic_line::tests:: \
  khmer_line_height \
  signal_feedback \
  status_reads_for_a_person \
  status_reports_privacy_safe_khmer_diagnostics \
  status_reports_labs

echo "==> 5/7 Python Khmer validation, vocabulary, and collection tests"
python3 -m unittest discover -s scripts -p 'test_khmer*.py'

echo "==> 6/7 Website & Licensing Worker tests + TypeScript strict check"
(
  cd "$ROOT/site"
  bun test
  bunx tsc --noEmit
)

echo "==> 7/7 Cloudflare Worker dry-run builds (staging & production)"
(
  cd "$ROOT/site"
  WRANGLER_HIDE_BANNER=true bunx wrangler deploy --config wrangler.license.jsonc --env staging --dry-run
  WRANGLER_HIDE_BANNER=true bunx wrangler deploy --config wrangler.license.jsonc --dry-run
)

echo "==> Checking release documentation & CI patch"
test -f "$ROOT/docs/soor-checkout.md"
test -f "$ROOT/docs/soor-launch-runbook.md"
test -f "$ROOT/docs/patches/soor-compile.patch"

echo ""
echo "ALL SOOR PHASE 6 LOCAL LAUNCH READINESS GATES PASSED."
