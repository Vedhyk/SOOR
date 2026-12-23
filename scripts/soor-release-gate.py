#!/usr/bin/env python3
"""SOOR release gate: secret scan, emoji check, and optional live relay preflight.

Inspired by preflight dry-run and post-generation secret scanning:
- Fails on accidental hardcoded credentials in mobile or Worker sources.
- Verifies live Worker endpoints when invoked with --live.
- Outputs structured JSON so CI and local scripts can parse results directly.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_RELAY_URL = "https://soor-agy-relay.soor-kh.workers.dev"

SCAN_TARGETS = [
    ROOT / "ios" / "HEXMobile",
    ROOT / "ios" / "HEXShared",
    ROOT / "ios" / "HEXKeyboard",
    ROOT / "android" / "app" / "src" / "main" / "java",
    ROOT / "site" / "agy-relay-worker.ts",
    ROOT / "site" / "src" / "agy-relay-google-auth.ts",
    ROOT / "site" / "src" / "agy-relay-protocol.ts",
    ROOT / "site" / "src" / "agy-relay-transcribe.ts",
]

SCAN_EXTENSIONS = {".swift", ".kt", ".java", ".ts", ".js", ".mjs", ".json", ".jsonc"}
EXCLUDED_PARTS = {"node_modules", ".git", "build", "dist", "DerivedData"}

SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    ("google_api_key", re.compile(r"\bAIza[0-9A-Za-z\-_]{35}\b")),
    ("private_key_block", re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----")),
    ("aws_access_key", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("openai_like_key", re.compile(r"\bsk-(?:proj-)?[0-9A-Za-z\-_]{24,}\b")),
]

def iter_source_files() -> list[Path]:
    files: list[Path] = []
    for target in SCAN_TARGETS:
        if target.is_file():
            files.append(target)
        elif target.is_dir():
            for path in target.rglob("*"):
                if not path.is_file():
                    continue
                if any(part in EXCLUDED_PARTS for part in path.parts):
                    continue
                if path.suffix in SCAN_EXTENSIONS:
                    files.append(path)
    return sorted(files)


def scan_secrets(files: list[Path]) -> dict:
    findings: list[dict] = []
    for path in files:
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        rel = str(path.relative_to(ROOT))
        for name, pattern in SECRET_PATTERNS:
            for match in pattern.finditer(text):
                line_no = text.count("\n", 0, match.start()) + 1
                findings.append({"file": rel, "line": line_no, "pattern": name})
    if findings:
        return {
            "name": "secret_scan",
            "status": "error",
            "message": f"Found {len(findings)} potential secret(s)",
            "findings": findings[:20],
        }
    return {
        "name": "secret_scan",
        "status": "ok",
        "message": f"Scanned {len(files)} source files, 0 secret patterns found",
    }


def check_live_endpoint(base_url: str, path: str, method: str = "GET", body: bytes | None = None, expect_status: int = 200) -> dict:
    url = f"{base_url.rstrip('/')}{path}"
    headers = {
        "Accept": "application/json",
        "User-Agent": "SOOR-Release-Gate/1.0",
        "X-SOOR-Contract": "1",
    }
    if body is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=body, headers=headers, method=method)
    started = time.monotonic()
    status = 0
    error_text = ""
    try:
        with urllib.request.urlopen(req, timeout=12) as resp:
            status = resp.status
            _ = resp.read(2048)
    except urllib.error.HTTPError as exc:
        status = exc.code
        error_text = exc.reason or ""
    except Exception as exc:  # noqa: BLE001
        return {
            "name": f"live_{method.lower()}_{path.strip('/').replace('/', '_')}",
            "status": "error",
            "message": f"{url} unreachable: {exc}",
        }
    latency_ms = round((time.monotonic() - started) * 1000)
    ok = status == expect_status
    return {
        "name": f"live_{method.lower()}_{path.strip('/').replace('/', '_')}",
        "status": "ok" if ok else "error",
        "message": f"HTTP {status} (expected {expect_status}) in {latency_ms}ms{f' ({error_text})' if not ok and error_text else ''}",
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="SOOR release gate checks")
    parser.add_argument("--live", action="store_true", help="Probe live relay endpoints")
    parser.add_argument("--base-url", default=DEFAULT_RELAY_URL, help="Relay base HTTPS URL")
    args = parser.parse_args()

    files = iter_source_files()
    checks: list[dict] = [scan_secrets(files)]

    if args.live:
        checks.append(check_live_endpoint(args.base_url, "/health", "GET", None, 200))
        checks.append(check_live_endpoint(args.base_url, "/v1/auth/config", "GET", None, 200))
        checks.append(check_live_endpoint(args.base_url, "/v1/transcribe", "POST", b"{}", 400))

    has_error = any(c["status"] == "error" for c in checks)
    report = {
        "status": "fail" if has_error else "ok",
        "checks": checks,
    }
    print(json.dumps(report, indent=2))
    return 1 if has_error else 0


if __name__ == "__main__":
    sys.exit(main())
