#!/usr/bin/env bash
set -euo pipefail

SCRATCH_DIR=".agents/scratch"
TARGET="${1:-$SCRATCH_DIR/swarm_memory.md}"
mkdir -p "$(dirname "$TARGET")"

if [ -f ".gitignore" ]; then
  if ! grep -Eq '(^|/)\.agents/scratch/?$' ".gitignore"; then
    echo "[WARN] .agents/scratch/ is not in .gitignore. Run: echo '.agents/scratch/' >> .gitignore"
  fi
else
  echo "[WARN] No .gitignore found in current directory. Keep .agents/scratch/ untracked."
fi

# Always clear stale per-session artifacts & hook markers so a new session never inherits old verdicts
rm -f "$SCRATCH_DIR/stop_hook_warned" \
      "$SCRATCH_DIR/candidates_eval.json" \
      "$SCRATCH_DIR/benchmark_diff.json" \
      "$SCRATCH_DIR/baseline.json" \
      "$SCRATCH_DIR/candidate.json"
printf '{}\n' > "$SCRATCH_DIR/strikes.json"
echo "[INFO] Cleared stale session artifacts (stop_hook_warned, candidates_eval/benchmark/baseline JSONs) and reset strikes.json."

if [ -f "$TARGET" ]; then
  echo "[INFO] $TARGET already exists. Appending new session marker."
  printf '\n---\n## New Session: %s\nSTATUS: IN_PROGRESS\nLOOP_COUNT: 0\n\n' "$(date '+%Y-%m-%d %H:%M:%S')" >> "$TARGET"
  exit 0
fi

cat << 'EOF' > "$TARGET"
# Swarm Blackboard Memory (Single-Writer: Parent Orchestrator ONLY)

STATUS: IN_PROGRESS
LOOP_COUNT: 0
TASK_TYPE: code_only

## 1. Phase 0 — Sharpened Engineering Spec
- **Core Goal:**
- **Repo Contract (`AGENTS.md` check wrapper / invariants):**
- **Constraints:**
- **Measurable Success Criteria:**
- **Constraint Boundary:** `[Internal Code Bug | External Boundary (API/Protocol/CDN/WAF/Token)]`
- **Pre-existing Unrelated Failures (if any):**

## 2. Baseline Measurement (`.agents/scratch/baseline.json`)
- **Command run:**
- **Key metrics (latency, pass/fail, throughput, resolution):**

## 3. Root-Cause Interrogation (5 Whys + What If?)
- **Why 1:**
- **Why 2:**
- **Why 3:**
- **Why 4:**
- **Why 5 (Root Cause):**
- **What If? (Assumption to break):**

## 4. Verified Codebase & External Facts
- **Impact / Call Graph (`gitnexus`/`semble`):**
- **Types / Diagnostics (`rust-analyzer-mcp`/`rustdocs-mcp`/`context7`):**
- **Fresh External Deep-Read (`donsetch` — include issue/commit dates):**
- **Applicable Playbook(s):**

## 5. Failed Hypotheses & 2-Strike / Circuit Breaker Log (Max 3 Loops)
- **[Loop 1]:**

## 6. 3-Layer Orthogonal Analysis & Hard-Veto Gate
- **Layer 1 (`tactical`):**
- **Layer 2 (`structural`):**
- **Layer 3 (`breakthrough`):**
- **Fast-Track Reason (if prototyping 1 candidate only):**
- **Benchmark Diff Summary (`.agents/scratch/benchmark_diff.json`):**
- **Locked Winner (`score_candidates.py` verdict):**

## 7. Pattern-Sweep, Prune & Cleanup
- **All callers swept:**
- **Dead sources / losing branches removed:**
- **Repo ship-gate check result:**
- **Breakthrough story appended? (`yes / n/a`):**
EOF

echo "[OK] Initialized $TARGET"
