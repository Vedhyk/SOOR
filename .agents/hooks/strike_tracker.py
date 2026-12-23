#!/usr/bin/env python3
"""PostToolUse 2-Strike Stop Rule tracker (v4.1).

Hardened against false strikes:
- Ignores pure read-only commands (rg, grep, git log/diff/show/status, cat, ls, echo, etc.).
- Never logs strikes when exit_code == 0; auto-resets strikes when a test/check command passes.
- Supports multi-language error signatures (Edge-TTS/HTTP/WAF, Rust, TypeScript/JS, Python, Go, Swift/Clang).
- Applies TTL expiry (default 6 hours) so yesterday's errors never collide with today's session.
"""
from __future__ import annotations
import argparse
import json
import os
import re
import shlex
import sys
import time
from pathlib import Path
from typing import Any, Dict, Optional, Tuple

DEFAULT_STATE = Path(".agents/scratch/strikes.json")
DEFAULT_TTL_SECONDS = 6 * 3600  # 6 hours

READ_ONLY_CMDS = {
    "rg", "grep", "egrep", "fgrep", "cat", "head", "tail", "less", "more",
    "ls", "find", "fd", "echo", "printf", "pwd", "which", "stat", "wc", "sed", "awk",
}
READ_ONLY_GIT_SUBCMDS = {
    "log", "diff", "show", "status", "branch", "blame", "rev-parse", "ls-files", "describe",
}
TEST_OR_CHECK_RE = re.compile(
    r"(scripts/check|\bpytest\b|\bunittest\b|verify_bundle|\bcargo\s+(?:\+\S+\s+)?(?:test|nextest|check)\b|\b(?:npm|pnpm|yarn|bun)\s+test\b|\bgo\s+test\b|\bswift\s+test\b)",
    re.IGNORECASE,
)

SIGNATURES = [
    # Network / WebSocket / Downloader / Anti-bot
    r"NoAudioReceived",
    r"close\s+1006",
    r"connection reset by peer",
    r"HTTP[/\s]*(?:1\.\d\s+)?(401|403|404|412|567)",
    r"\bWAF\b",
    r"mSpadea",
    r"black\s*screen",
    # Rust
    r"error\[E\d+\]",
    r"panicked at",
    r"assertion\s+(?:left\s*==\s*right\s+)?failed",
    # TypeScript / JavaScript
    r"\bTS\d{4}\b",
    # Python / JS common runtime exceptions
    r"\b(?:TypeError|AttributeError|ModuleNotFoundError|ImportError|AssertionError|KeyError|ValueError|RuntimeError|ReferenceError|SyntaxError|TimeoutError):",
    # Go
    r"\bpanic:",
    # Swift / Clang / GCC compiler error lines
    r":\d+:\d+:\s*error:",
]

PASS_SUMMARY_RE = re.compile(r"\b(passed|ok)\b", re.IGNORECASE)
EXPLICIT_FAIL_RE = re.compile(
    r"(FAILED|Traceback|panicked at|error\[E\d+\]|\bTS\d{4}\b|\bpanic:|:\d+:\d+:\s*error:)",
    re.IGNORECASE,
)


def _strip_env_prefix(tokens: list[str]) -> list[str]:
    idx = 0
    while idx < len(tokens) and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", tokens[idx]):
        idx += 1
    if idx < len(tokens) and os.path.basename(tokens[idx]) == "env":
        idx += 1
        while idx < len(tokens) and (tokens[idx].startswith("-") or "=" in tokens[idx]):
            idx += 1
    return tokens[idx:]


def is_read_only_command(cmd: str) -> bool:
    if not cmd or not cmd.strip():
        return False
    # Never treat chained/subshell commands as pure read-only
    if re.search(r"(&&|\|\||;|`|\$\()", cmd):
        return False
    stages = [s.strip() for s in cmd.split("|") if s.strip()]
    if not stages:
        return False
    for stage in stages:
        try:
            tokens = shlex.split(stage)
        except ValueError:
            tokens = stage.split()
        tokens = _strip_env_prefix(tokens)
        if not tokens:
            return False
        exe = os.path.basename(tokens[0])
        if exe in READ_ONLY_CMDS:
            continue
        if exe == "git":
            # Find git subcommand skipping global flags like -C <dir>, --no-pager
            sub = None
            i = 1
            while i < len(tokens):
                t = tokens[i]
                if t in ("-C", "-c", "--git-dir", "--work-tree"):
                    i += 2
                    continue
                if t.startswith("-"):
                    i += 1
                    continue
                sub = t
                break
            if sub in READ_ONLY_GIT_SUBCMDS:
                continue
        return False
    return True


def parse_stdin(raw: str) -> Tuple[str, Optional[int], str]:
    """Schema-flexible parser supporting common hook JSON payloads or plain text."""
    raw_stripped = raw.strip()
    if not raw_stripped:
        return "", None, ""
    try:
        payload = json.loads(raw_stripped)
    except json.JSONDecodeError:
        return raw, None, ""

    if not isinstance(payload, dict):
        return raw, None, ""

    exit_code: Optional[int] = None
    command = ""
    for container in (payload, payload.get("tool_input"), payload.get("input"), payload.get("args")):
        if isinstance(container, dict) and not command:
            for k in ("command", "CommandLine", "cmd"):
                if isinstance(container.get(k), str) and container[k].strip():
                    command = container[k].strip()
                    break

    for k in ("exit_code", "exitCode", "returncode", "status_code"):
        if isinstance(payload.get(k), int) and not isinstance(payload.get(k), bool):
            exit_code = payload[k]
            break

    chunks = []
    for container in (payload, payload.get("tool_response"), payload.get("response"), payload.get("result")):
        if isinstance(container, dict):
            if exit_code is None:
                for k in ("exit_code", "exitCode", "returncode"):
                    if isinstance(container.get(k), int) and not isinstance(container.get(k), bool):
                        exit_code = container[k]
                        break
            for k in ("stderr", "stdout", "output", "error", "message", "content"):
                v = container.get(k)
                if isinstance(v, str) and v.strip():
                    chunks.append(v)
        elif isinstance(container, str) and container.strip():
            chunks.append(container)

    return "\n".join(chunks), exit_code, command


def extract_signature(text: str, exit_code: Optional[int]) -> str:
    if not text.strip():
        return ""
    # Never record a strike on exit_code == 0
    if exit_code == 0:
        return ""
    # When exit_code is unknown (raw text piped), guard against passing test summaries
    if exit_code is None and PASS_SUMMARY_RE.search(text) and not EXPLICIT_FAIL_RE.search(text):
        return ""
    for pat in SIGNATURES:
        m = re.search(pat, text, re.IGNORECASE)
        if m:
            return re.sub(r"\s+", " ", m.group(0).strip().lower())
    return ""


def load_state(path: Path, now: float, ttl_seconds: int) -> Dict[str, Dict[str, Any]]:
    if not path.exists():
        return {}
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(raw, dict):
            return {}
    except (OSError, json.JSONDecodeError):
        return {}

    cleaned: Dict[str, Dict[str, Any]] = {}
    for sig, val in raw.items():
        if isinstance(val, int):
            # Backwards compatibility with v4.0 integer format
            cleaned[sig] = {"count": val, "last_seen": now}
        elif isinstance(val, dict):
            count = int(val.get("count", 0))
            last_seen = float(val.get("last_seen", now))
            if count > 0 and (ttl_seconds <= 0 or (now - last_seen) <= ttl_seconds):
                cleaned[sig] = {"count": count, "last_seen": last_seen}
    return cleaned


def save_state(path: Path, state: Dict[str, Dict[str, Any]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="2-Strike error signature tracker (v4.1).")
    parser.add_argument("--state-file", default=str(DEFAULT_STATE))
    parser.add_argument("--threshold", type=int, default=2)
    parser.add_argument("--ttl-seconds", type=int, default=DEFAULT_TTL_SECONDS)
    parser.add_argument("--now", type=float, default=None, help="Optional Unix timestamp override (for testing)")
    parser.add_argument("--reset", nargs="?", const="__ALL__", help="Reset all or a specific signature")
    parser.add_argument("--status", action="store_true", help="Print active non-expired strike counts")
    args = parser.parse_args()

    now = args.now if args.now is not None else time.time()
    state_path = Path(args.state_file)
    state = load_state(state_path, now, args.ttl_seconds)

    if args.status:
        print(json.dumps(state, indent=2))
        return 0

    if args.reset is not None:
        if args.reset == "__ALL__":
            state = {}
        else:
            state.pop(args.reset.lower(), None)
        save_state(state_path, state)
        print(json.dumps({"action": "RESET_OK", "remaining": state}))
        return 0

    raw = sys.stdin.read()
    text, exit_code, command = parse_stdin(raw)

    if is_read_only_command(command):
        print(json.dumps({"action": "CONTINUE", "reason": "read_only_command", "signature": None}))
        return 0

    if exit_code == 0:
        if command and TEST_OR_CHECK_RE.search(command) and state:
            save_state(state_path, {})
            print(json.dumps({"action": "AUTO_RESET_ON_PASS", "signature": None}))
            return 0
        print(json.dumps({"action": "CONTINUE", "signature": None}))
        return 0

    sig = extract_signature(text, exit_code)
    if not sig:
        print(json.dumps({"action": "CONTINUE", "signature": None}))
        return 0

    prev_count = int(state.get(sig, {}).get("count", 0))
    new_count = prev_count + 1
    state[sig] = {"count": new_count, "last_seen": now}
    save_state(state_path, state)

    if new_count >= args.threshold:
        print(json.dumps({
            "action": "TWO_STRIKE_PIVOT_REQUIRED",
            "signature": sig,
            "count": new_count,
            "directive": (
                "STOP symptom patching (no extra retry/sleep/cooldown/backoff). "
                "Classify Internal Bug vs External Boundary, then run donsetch + "
                "context7 + upstream GitHub Issues (check commit dates) and test "
                "an isolated branch/tmp spike."
            ),
        }, indent=2))
        return 2

    print(json.dumps({"action": "STRIKE_LOGGED", "signature": sig, "count": new_count}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
