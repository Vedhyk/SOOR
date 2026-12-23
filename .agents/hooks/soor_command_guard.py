#!/usr/bin/env python3
"""SOOR-only PreToolUse guard (v4.1): block direct `cargo test` / `cargo +toolchain test` / `cargo nextest`
(including inside `bash -c` / `sh -c` / `zsh -c`) without false-positiving on `rg`, `echo`, or `git log`."""
from __future__ import annotations

import json
import os
import re
import shlex
import sys

SHELL_WRAPPERS = {"bash", "sh", "zsh", "dash"}


def extract_command(raw: str) -> str:
    try:
        data = json.loads(raw)
        if isinstance(data, dict):
            tool_call = data.get("toolCall")
            containers = [data, data.get("tool_input"), data.get("input"), data.get("args")]
            if isinstance(tool_call, dict):
                containers.insert(0, tool_call.get("args"))
                containers.insert(1, tool_call.get("arguments"))
            for container in containers:
                if isinstance(container, dict):
                    cmd = container.get("command") or container.get("CommandLine") or container.get("cmd")
                    if isinstance(cmd, str):
                        return cmd
    except json.JSONDecodeError:
        pass
    return raw


def _strip_wrappers(tokens: list[str]) -> list[str]:
    idx = 0
    while idx < len(tokens):
        t = tokens[idx]
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", t):
            idx += 1
            continue
        if os.path.basename(t) in ("env", "time", "nohup"):
            idx += 1
            continue
        break
    return tokens[idx:]


def is_forbidden_cargo_invocation(cmd: str, depth: int = 0) -> bool:
    if not cmd.strip() or depth > 3:
        return False
    segments = re.split(r"(?:&&|\|\||;|\|)", cmd)
    for seg in segments:
        seg = seg.strip()
        if not seg:
            continue
        try:
            tokens = shlex.split(seg)
        except ValueError:
            tokens = seg.split()
        tokens = _strip_wrappers(tokens)
        if not tokens:
            continue
        exe = os.path.basename(tokens[0])

        # Unwrap subshell invocations like: bash -c "cargo test --lib" or sh -lc "cargo nextest run"
        if exe in SHELL_WRAPPERS:
            for j, tok in enumerate(tokens[1:], start=1):
                if re.match(r"^-[A-Za-z]*c[A-Za-z]*$", tok) and j + 1 < len(tokens):
                    if is_forbidden_cargo_invocation(tokens[j + 1], depth + 1):
                        return True
            continue

        if exe != "cargo":
            continue

        i = 1
        while i < len(tokens):
            tok = tokens[i]
            if tok.startswith("+"):
                i += 1
                continue
            if tok in ("-C", "--manifest-path", "--target-dir", "--color", "--config", "-Z"):
                i += 2
                continue
            if tok.startswith("-"):
                i += 1
                continue
            if tok in ("test", "nextest"):
                return True
            break
    return False


def main() -> int:
    cmd = extract_command(sys.stdin.read())
    if is_forbidden_cargo_invocation(cmd):
        print(json.dumps({
            "decision": "deny",
            "reason": "SOOR repo invariant: use `scripts/check [filter]` instead of raw `cargo test` / `cargo nextest` (see SOOR/AGENTS.md)."
        }))
        return 0
    print(json.dumps({"decision": "allow"}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
