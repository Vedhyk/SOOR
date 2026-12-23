#!/usr/bin/env python3
"""Antigravity SessionStart protojson wrapper for session_start_check.sh."""
import json
import os
import subprocess
import sys


def main() -> int:
    hook_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.abspath(os.path.join(hook_dir, "..", ".."))
    script = os.path.join(hook_dir, "session_start_check.sh")
    try:
        proc = subprocess.run(
            ["bash", script],
            cwd=repo_root,
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )
        text = (proc.stdout or "").strip()
    except Exception as exc:
        text = f"[swarm-session] WARN: session_start_check failed: {exc}"

    if not text:
        print("{}")
        return 0

    print(
        json.dumps(
            {
                "injectSteps": [
                    {"systemMessage": {"systemMessage": text}}
                ]
            }
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
