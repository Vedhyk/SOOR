---
description: Sweep a verified breakthrough winner across all callers/entrypoints and prune dead sources.
---

# Workflow: Pattern-Sweep & Prune

1. Confirm a single winning solution already passed `score_candidates.py` (`PROCEED_TO_FINALIZE`).
2. Find every caller, config default, and duplicated path using `gitnexus` / `semble` (fallback: `rg`).
3. Promote the winning default everywhere relevant — keep a clean safety-net fallback only for genuine transient failures (never silent downgrades).
4. Remove dead mirrors, deprecated workarounds, and losing prototype branches / `tmp/` spikes.
5. Run `gitnexus` `detect_changes` (if present) and the repo's `AGENTS.md` check wrapper.
6. Confirm zero stray files at repo root (`git status`).
