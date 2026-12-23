#!/usr/bin/env bash
set -u

echo "=== Breakthrough Swarm Environment Check ==="
echo "[CORE TOOLS]"
for cmd in git rg python3; do
  if command -v "$cmd" >/dev/null 2>&1; then
    echo "  [OK] $cmd ($(command -v "$cmd"))"
  else
    echo "  [WARN] $cmd missing (recommended core tool)"
  fi
done

echo "[OPTIONAL / REPO-SPECIFIC TOOLS]"
for cmd in cargo cargo-nextest node bun ffprobe; do
  if command -v "$cmd" >/dev/null 2>&1; then
    echo "  [INFO] $cmd available"
  else
    echo "  [OPTIONAL] $cmd not found (skip unless required by this repo)"
  fi
done

if [ -f ".gitnexus/run.cjs" ]; then
  echo "  [INFO] .gitnexus/run.cjs present in repo"
else
  echo "  [OPTIONAL] .gitnexus/run.cjs not found (fallback: rg + git log)"
fi

if [ -x "scripts/check" ] || [ -f "scripts/check" ]; then
  echo "  [INFO] repo wrapper scripts/check detected (check AGENTS.md for usage)"
else
  echo "  [OPTIONAL] scripts/check not present (use repo's documented test runner)"
fi

if [ -f "AGENTS.md" ]; then
  echo "  [OK] AGENTS.md found — read repo invariants before editing"
else
  echo "  [INFO] No root AGENTS.md found"
fi

if [ -f ".gitignore" ] && grep -Eq '(^|/)\.agents/scratch/?$' ".gitignore"; then
  echo "  [OK] .agents/scratch/ is gitignored"
else
  echo "  [WARN] .agents/scratch/ not listed in .gitignore — add it to prevent dirty git status"
fi

if command -v git >/dev/null 2>&1 && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  dirty_count="$(git status --porcelain 2>/dev/null | wc -l | tr -d ' ')"
  if [ "${dirty_count:-0}" -gt 0 ]; then
    echo "  [WARN] Working tree has $dirty_count uncommitted change(s) — stash/commit before branch spikes or rollback"
  else
    echo "  [OK] Working tree is clean"
  fi
fi

exit 0
