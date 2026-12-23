#!/usr/bin/env python3
"""Non-looping, multi-session Stop hook gate for active Tier 2 Swarm sessions (v4.1).

Fixes from v4.0 audit:
- Reads the LAST `STATUS:` marker in swarm_memory.md (multi-session safe).
- Searches SWARM_SKILL_DIR, repo .agents/skills, global ~/.gemini/antigravity/skills, and bundle path.
- NEVER silently passes if score_candidates.py is missing.
- Passes --benchmark-diff automatically when .agents/scratch/benchmark_diff.json exists.
- Preserves zero-infinite-loop guarantee (ESCALATED always exits 0; warns at most once per session).
"""
from __future__ import annotations
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Optional

ROOT_DIRTY_FILES = ("swarm_memory.md", "candidates_eval.json", "baseline.json", "candidate.json", "benchmark_diff.json")


def find_scorer(repo_root: Path) -> Optional[Path]:
    candidates = []
    env_dir = os.environ.get("SWARM_SKILL_DIR")
    if env_dir:
        candidates.append(Path(env_dir).expanduser() / "scripts" / "score_candidates.py")
    candidates.extend([
        repo_root / ".agents" / "skills" / "husband-to-wife-breakthrough-swarm" / "scripts" / "score_candidates.py",
        Path.home() / ".gemini" / "antigravity" / "skills" / "husband-to-wife-breakthrough-swarm" / "scripts" / "score_candidates.py",
        Path(__file__).resolve().parent.parent / "skills" / "husband-to-wife-breakthrough-swarm" / "scripts" / "score_candidates.py",
    ])
    for p in candidates:
        if p.exists() and p.is_file():
            return p
    return None


def check_repo(repo_root: Path) -> tuple[dict, int]:
    scratch = repo_root / ".agents" / "scratch"
    memory = scratch / "swarm_memory.md"
    eval_file = scratch / "candidates_eval.json"
    diff_file = scratch / "benchmark_diff.json"
    warn_marker = scratch / "stop_hook_warned"

    if not memory.exists():
        return {"action": "ALLOW_STOP", "reason": "No active Swarm session."}, 0

    text = memory.read_text(encoding="utf-8", errors="replace")
    matches = re.findall(r"^STATUS:\s*(\w+)", text, re.MULTILINE)
    status = matches[-1].upper() if matches else "IN_PROGRESS"

    dirty_root = [f for f in ROOT_DIRTY_FILES if (repo_root / f).exists()]
    issues = []
    if dirty_root:
        issues.append(f"Move stray scratch files out of repo root into .agents/scratch/: {', '.join(dirty_root)}")

    if status == "ESCALATED":
        return {
            "action": "ALLOW_STOP",
            "status": "ESCALATED",
            "warnings": issues + ["Confirm losing prototype branches/tmp spikes were reverted cleanly."],
        }, 0

    if status == "FINALIZED":
        if not eval_file.exists():
            issues.append("STATUS is FINALIZED but .agents/scratch/candidates_eval.json is missing.")
        else:
            scorer = find_scorer(repo_root)
            if scorer is None:
                issues.append(
                    "Cannot locate score_candidates.py to verify candidates_eval.json "
                    "(install skill under .agents/skills/ or ~/.gemini/antigravity/skills/, or set SWARM_SKILL_DIR)."
                )
            else:
                cmd = [sys.executable, str(scorer), str(eval_file)]
                if diff_file.exists():
                    cmd.extend(["--benchmark-diff", str(diff_file)])
                proc = subprocess.run(cmd, capture_output=True, text=True)
                if proc.returncode != 0:
                    issues.append("candidates_eval.json did NOT pass score_candidates.py >=90% Hard-Veto Gate.")

        if not issues:
            if warn_marker.exists():
                warn_marker.unlink(missing_ok=True)
            return {"action": "ALLOW_STOP", "status": "FINALIZED", "reason": "Gate verified and workspace clean."}, 0
    else:
        issues.append(
            f"swarm_memory.md latest STATUS is {status} "
            "(set STATUS: FINALIZED after gate or STATUS: ESCALATED with rollback report)."
        )

    if warn_marker.exists():
        return {
            "action": "ALLOW_STOP",
            "status": status,
            "reason": "Stop hook already warned once — allowing stop to prevent infinite loop.",
            "warnings": issues,
        }, 0

    scratch.mkdir(parents=True, exist_ok=True)
    warn_marker.write_text("warned\n", encoding="utf-8")
    return {
        "action": "WARN_BEFORE_STOP",
        "status": status,
        "issues": issues,
    }, 2


def main() -> int:
    parser = argparse.ArgumentParser(description="Non-looping multi-session Stop hook gate.")
    parser.add_argument("--repo-root", default=".", help="Repo root directory")
    parser.add_argument("--reset-warn", action="store_true", help="Clear one-shot warning marker")
    args = parser.parse_args()

    repo_root = Path(args.repo_root).resolve()
    if args.reset_warn:
        (repo_root / ".agents" / "scratch" / "stop_hook_warned").unlink(missing_ok=True)
        print(json.dumps({"action": "RESET_OK"}))
        return 0

    result, code = check_repo(repo_root)
    print(json.dumps(result, indent=2))
    return code


if __name__ == "__main__":
    sys.exit(main())
