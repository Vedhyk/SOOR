#!/usr/bin/env python3
"""Compare real Before vs After benchmark JSON files with downgrade & regression detection."""
from __future__ import annotations
import argparse
import json
import math
import sys
from typing import Any, Dict, List, Optional, Tuple


def _is_num(val: Any) -> bool:
    return isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(val)


def validate_record(data: Any, role: str) -> List[str]:
    errors: List[str] = []
    if not isinstance(data, dict):
        return [f"{role}: root must be a JSON object"]

    for req in ("samples", "passed", "failed", "duration_seconds"):
        if req not in data:
            errors.append(f"{role}: missing required field '{req}'")

    samples = data.get("samples")
    passed = data.get("passed")
    failed = data.get("failed")
    duration = data.get("duration_seconds")

    if not isinstance(samples, int) or isinstance(samples, bool) or samples <= 0:
        errors.append(f"{role}: 'samples' must be a positive integer")
    if not isinstance(passed, int) or isinstance(passed, bool) or passed < 0:
        errors.append(f"{role}: 'passed' must be a non-negative integer")
    if not isinstance(failed, int) or isinstance(failed, bool) or failed < 0:
        errors.append(f"{role}: 'failed' must be a non-negative integer")
    if (
        isinstance(samples, int)
        and isinstance(passed, int)
        and isinstance(failed, int)
        and passed + failed != samples
    ):
        errors.append(f"{role}: passed ({passed}) + failed ({failed}) must equal samples ({samples})")

    if not _is_num(duration) or duration <= 0:
        errors.append(f"{role}: 'duration_seconds' must be a positive finite number")

    for opt in ("retries", "silent_fallback_count"):
        val = data.get(opt)
        if val is not None and (not isinstance(val, int) or isinstance(val, bool) or val < 0):
            errors.append(f"{role}: '{opt}' must be null or a non-negative integer")

    for opt in ("throughput_kbps", "resolution_height"):
        val = data.get(opt)
        if val is not None and (not _is_num(val) or val < 0):
            errors.append(f"{role}: '{opt}' must be null or a non-negative number")

    return errors


def _ratio(numerator: float, denominator: float) -> Optional[float]:
    if denominator == 0:
        return None
    return round(numerator / denominator, 2)


def compare(baseline: Dict[str, Any], candidate: Dict[str, Any]) -> Dict[str, Any]:
    b_sps = baseline["duration_seconds"] / baseline["samples"]
    c_sps = candidate["duration_seconds"] / candidate["samples"]
    b_pass_pct = (baseline["passed"] / baseline["samples"]) * 100.0
    c_pass_pct = (candidate["passed"] / candidate["samples"]) * 100.0

    b_kbps = baseline.get("throughput_kbps")
    c_kbps = candidate.get("throughput_kbps")
    throughput_speedup_x = _ratio(c_kbps, b_kbps) if (_is_num(b_kbps) and _is_num(c_kbps) and b_kbps > 0) else None

    b_res = baseline.get("resolution_height")
    c_res = candidate.get("resolution_height")
    resolution_downgraded = bool(_is_num(b_res) and _is_num(c_res) and c_res < b_res)
    resolution_improved = bool(_is_num(b_res) and _is_num(c_res) and c_res > b_res)

    c_silent = candidate.get("silent_fallback_count")
    silent_fallback_detected = bool(isinstance(c_silent, int) and c_silent > 0)

    b_retries = baseline.get("retries")
    c_retries = candidate.get("retries")
    retry_delta = (c_retries - b_retries) if (isinstance(b_retries, int) and isinstance(c_retries, int)) else None

    speedup_x = _ratio(b_sps, c_sps)

    reasons: List[str] = []
    if resolution_downgraded:
        reasons.append(f"Resolution downgraded: {b_res}p -> {c_res}p")
    if silent_fallback_detected:
        reasons.append(f"Candidate introduced {c_silent} silent fallback(s)")
    if c_pass_pct < b_pass_pct:
        reasons.append(f"Pass rate regressed: {b_pass_pct:.1f}% -> {c_pass_pct:.1f}%")
    if retry_delta is not None and retry_delta > 0:
        reasons.append(f"Retries regressed: {b_retries} -> {c_retries} (+{retry_delta})")
    # Flag latency regression when baseline was already 100% passing and candidate got >15% slower per sample
    if b_pass_pct >= 100.0 and c_sps > b_sps * 1.15:
        reasons.append(f"Per-sample latency regressed: {b_sps:.3f}s -> {c_sps:.3f}s")

    improved_signals: List[str] = []
    if c_pass_pct > b_pass_pct:
        improved_signals.append(f"Pass rate improved: {b_pass_pct:.1f}% -> {c_pass_pct:.1f}%")
    if speedup_x is not None and speedup_x >= 1.1:
        improved_signals.append(f"Per-sample speed improved {speedup_x}x ({b_sps:.3f}s -> {c_sps:.3f}s)")
    if throughput_speedup_x is not None and throughput_speedup_x >= 1.1:
        improved_signals.append(f"Throughput improved {throughput_speedup_x}x ({b_kbps} -> {c_kbps} KB/s)")
    if resolution_improved and c_pass_pct >= b_pass_pct:
        improved_signals.append(f"Resolution improved: {b_res}p -> {c_res}p")
    if retry_delta is not None and retry_delta < 0 and c_pass_pct >= b_pass_pct:
        improved_signals.append(f"Retries reduced: {b_retries} -> {c_retries} ({retry_delta})")

    if reasons and not improved_signals:
        verdict = "REGRESSED"
    elif reasons:
        verdict = "MIXED_WITH_REGRESSION"
    elif improved_signals:
        verdict = "IMPROVED"
    else:
        verdict = "NO_MEANINGFUL_GAIN"

    return {
        "verdict": verdict,
        "baseline_label": baseline.get("label", "baseline"),
        "candidate_label": candidate.get("label", "candidate"),
        "metrics": {
            "baseline_pass_rate_pct": round(b_pass_pct, 2),
            "candidate_pass_rate_pct": round(c_pass_pct, 2),
            "pass_rate_delta_pct": round(c_pass_pct - b_pass_pct, 2),
            "baseline_failed": baseline["failed"],
            "candidate_failed": candidate["failed"],
            "baseline_sec_per_sample": round(b_sps, 4),
            "candidate_sec_per_sample": round(c_sps, 4),
            "speedup_per_sample_x": speedup_x,
            "throughput_speedup_x": throughput_speedup_x,
            "retry_delta": retry_delta,
            "resolution_downgraded": resolution_downgraded,
            "silent_fallback_detected": silent_fallback_detected,
        },
        "improvements": improved_signals,
        "regressions": reasons,
    }


def load_json(path: str) -> Tuple[Optional[Any], Optional[str]]:
    try:
        with open(path, "r", encoding="utf-8") as f:
            return json.load(f), None
    except (OSError, json.JSONDecodeError) as exc:
        return None, f"Failed to read {path}: {exc}"


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare Before vs After benchmark JSON files.")
    parser.add_argument("--baseline", required=True, help="Path to baseline JSON")
    parser.add_argument("--candidate", required=True, help="Path to candidate JSON")
    parser.add_argument("--output", help="Optional output path for diff JSON")
    args = parser.parse_args()

    b_data, b_err = load_json(args.baseline)
    c_data, c_err = load_json(args.candidate)
    errors = [e for e in (b_err, c_err) if e]
    if not errors:
        errors.extend(validate_record(b_data, "baseline"))
        errors.extend(validate_record(c_data, "candidate"))

    if errors:
        print(json.dumps({"verdict": "INVALID_INPUT", "errors": errors}, indent=2), file=sys.stderr)
        return 1

    result = compare(b_data, c_data)
    rendered = json.dumps(result, indent=2)
    if args.output:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(rendered + "\n")
    print(rendered)
    return 0 if result["verdict"] == "IMPROVED" else 2


if __name__ == "__main__":
    sys.exit(main())
