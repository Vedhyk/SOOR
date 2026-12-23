#!/usr/bin/env bash
# Fast, read-only SessionStart check (<1s). Never mutates repo state.
set -u

echo "[swarm-session] Checking quick environment readiness..."
missing=""
for cmd in git rg python3; do
  command -v "$cmd" >/dev/null 2>&1 || missing="$missing $cmd"
done
[ -n "$missing" ] && echo "[swarm-session] WARN: missing core tools:$missing" || echo "[swarm-session] OK: core tools present"

if [ -f ".gitnexus/run.cjs" ]; then
  echo "[swarm-session] INFO: .gitnexus detected"
  if command -v git >/dev/null 2>&1 && command -v python3 >/dev/null 2>&1 && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    head_ts="$(git log -1 --format=%ct 2>/dev/null || echo 0)"
    idx_ts="$(python3 -c 'import os, pathlib; files=[p.stat().st_mtime for p in pathlib.Path(".gitnexus").rglob("*") if p.is_file()]; print(int(max(files)) if files else 0)' 2>/dev/null || echo 0)"
    if [ "${head_ts:-0}" -gt 0 ] && [ "${idx_ts:-0}" -gt 0 ] && [ "$idx_ts" -lt "$head_ts" ]; then
      echo "[swarm-session] WARN: .gitnexus index appears older than HEAD commit — consider refreshing before impact analysis"
    fi
  fi
fi

if [ -f "AGENTS.md" ]; then
  echo "[swarm-session] INFO: AGENTS.md present — follow repo invariants"
fi
if [ -f "docs/research/comfort-zone-breakthrough-stories.md" ]; then
  echo "[swarm-session] INFO: breakthrough stories log found (check before researching from scratch)"
fi
if [ -f ".agents/scratch/swarm_memory.md" ]; then
  echo "[swarm-session] INFO: active .agents/scratch/swarm_memory.md exists"
fi
exit 0
