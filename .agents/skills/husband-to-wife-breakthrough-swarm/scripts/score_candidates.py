#!/usr/bin/env python3
"""Deterministic Top-3 candidate scorer with strict validation, benchmark cross-check, and Hard Veto Gates.

Exit codes:
  0 -> PROCEED_TO_FINALIZE (non-vetoed winner with score >= threshold)
  1 -> INVALID_INPUT (schema/range/empty JSON/missing fast_track_reason error)
  2 -> TRIGGER_REANALYSIS_LOOP (no candidate cleared vetoes & threshold)
"""
from __future__ import annotations
import argparse
import json
import math
import sys
from typing import Any, Dict, List, Optional

WEIGHTS = {
    "tests_passed": 0.40,         # 0-100: scoped unit/integration pass rate
    "diagnostics_clean": 0.20,    # 0-100: compiler/type/lint cleanliness
    "root_cause_depth": 0.20,     # 0-100: addresses 5-Whys root cause vs symptom
    "blast_radius_safety": 0.20,  # 0-100: minimal regression risk (gitnexus/semble)
}
VALID_LAYERS = {"tactical", "structural", "breakthrough"}
VALID_TASK_TYPES = {"code_only", "media", "ui", "network"}
E2E_REQUIRED_TYPES = {"media", "ui", "network"}
VALID_BENCHMARK_VERDICTS = {
    "IMPROVED",
    "NO_MEANINGFUL_GAIN",
    "MIXED_WITH_REGRESSION",
    "REGRESSED",
    "NOT_APPLICABLE",
}
REGRESSION_VERDICTS = {"REGRESSED", "MIXED_WITH_REGRESSION"}


def _is_valid_score(val: Any) -> bool:
    return isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(val) and 0 <= val <= 100


def validate_candidates(data: Any) -> List[str]:
    errors: List[str] = []
    if not isinstance(data, list) or len(data) == 0:
        return ["Input JSON must be a non-empty array of candidate objects."]

    if len(data) == 1:
        only = data[0]
        if isinstance(only, dict):
            ftr = only.get("fast_track_reason")
            if not isinstance(ftr, str) or not ftr.strip():
                errors.append(
                    "Single-candidate evaluation requires a non-empty 'fast_track_reason' "
                    "(otherwise compare at least 2 orthogonal candidates)."
                )

    seen_names = set()
    for idx, c in enumerate(data):
        prefix = f"candidate[{idx}]"
        if not isinstance(c, dict):
            errors.append(f"{prefix}: must be a JSON object")
            continue

        name = c.get("name")
        if not isinstance(name, str) or not name.strip():
            errors.append(f"{prefix}: 'name' must be a non-empty string")
        elif name in seen_names:
            errors.append(f"{prefix}: duplicate candidate name '{name}'")
        else:
            seen_names.add(name)

        layer = c.get("layer")
        if not isinstance(layer, str) or layer.strip().lower() not in VALID_LAYERS:
            errors.append(f"{prefix}: 'layer' must be one of {sorted(VALID_LAYERS)}")

        task_type = c.get("task_type")
        if not isinstance(task_type, str) or task_type.strip().lower() not in VALID_TASK_TYPES:
            errors.append(f"{prefix}: 'task_type' must be one of {sorted(VALID_TASK_TYPES)}")

        bv = c.get("benchmark_verdict")
        if not isinstance(bv, str) or bv.strip().upper() not in VALID_BENCHMARK_VERDICTS:
            errors.append(f"{prefix}: 'benchmark_verdict' must be one of {sorted(VALID_BENCHMARK_VERDICTS)}")

        ev_cmd = c.get("evidence_command")
        if not isinstance(ev_cmd, str) or not ev_cmd.strip():
            errors.append(f"{prefix}: 'evidence_command' must be a non-empty string documenting the verification command")

        for bool_field in (
            "has_baseline_comparison",
            "silent_downgrade_detected",
            "real_e2e_verified",
            "tool_errors_unresolved",
        ):
            if bool_field not in c or not isinstance(c[bool_field], bool):
                errors.append(f"{prefix}: '{bool_field}' must be an explicit boolean (true/false)")

        if "dead_sources_pruned" in c and not isinstance(c["dead_sources_pruned"], bool):
            errors.append(f"{prefix}: optional 'dead_sources_pruned' must be a boolean if provided")

        metrics = c.get("metrics")
        if not isinstance(metrics, dict):
            errors.append(f"{prefix}: 'metrics' must be a JSON object")
            continue

        for k in WEIGHTS:
            if k not in metrics:
                errors.append(f"{prefix}.metrics: missing required key '{k}'")
            elif not _is_valid_score(metrics[k]):
                errors.append(f"{prefix}.metrics.{k}: must be a finite number in [0, 100]")

    return errors


def evaluate_candidate(
    c: Dict[str, Any],
    threshold: float,
    benchmark_diff: Optional[Dict[str, Any]] = None,
) -> Dict[str, Any]:
    metrics = c["metrics"]
    task_type = c["task_type"].strip().lower()
    bv = c["benchmark_verdict"].strip().upper()
    weighted_score = round(sum(metrics[k] * w for k, w in WEIGHTS.items()), 2)

    vetoes: List[str] = []
    if metrics["tests_passed"] < 100:
        vetoes.append(f"Scoped tests_passed is {metrics['tests_passed']}% (<100% hard veto)")
    if metrics["diagnostics_clean"] < 100:
        vetoes.append(f"diagnostics_clean is {metrics['diagnostics_clean']}% (<100% hard veto)")
    if not c["has_baseline_comparison"]:
        vetoes.append("Missing Before->After baseline comparison")
    if bv in REGRESSION_VERDICTS:
        vetoes.append(f"benchmark_verdict is {bv} (regression hard veto)")
    if c["silent_downgrade_detected"]:
        vetoes.append("Silent downgrade or fake fallback detected (e.g., 1080p->720p, silent clip)")
    if c["tool_errors_unresolved"]:
        vetoes.append("Unresolved tool, build, or runtime errors present")
    if task_type in E2E_REQUIRED_TYPES and not c["real_e2e_verified"]:
        vetoes.append(f"task_type '{task_type}' requires real_e2e_verified=true")

    # Cross-check against external benchmark_diff.json if provided
    if benchmark_diff is not None:
        diff_verdict = str(benchmark_diff.get("verdict", "")).upper()
        diff_metrics = benchmark_diff.get("metrics", {}) if isinstance(benchmark_diff.get("metrics"), dict) else {}
        if diff_metrics.get("resolution_downgraded") is True and bv == "IMPROVED":
            vetoes.append("External benchmark_diff.json detected resolution_downgraded=true")
        if diff_metrics.get("silent_fallback_detected") is True and bv == "IMPROVED":
            vetoes.append("External benchmark_diff.json detected silent_fallback_detected=true")
        if diff_verdict in REGRESSION_VERDICTS and bv not in REGRESSION_VERDICTS:
            vetoes.append(
                f"External benchmark_diff.json verdict is {diff_verdict}, contradicting candidate benchmark_verdict='{bv}'"
            )
        elif diff_verdict == "NO_MEANINGFUL_GAIN" and bv == "IMPROVED":
            vetoes.append(
                "External benchmark_diff.json verdict is NO_MEANINGFUL_GAIN, contradicting claimed benchmark_verdict='IMPROVED'"
            )

    warnings: List[str] = []
    if c.get("dead_sources_pruned") is False:
        warnings.append("Dead sources / unused fallbacks not pruned yet")
    if bv == "NO_MEANINGFUL_GAIN":
        warnings.append("Benchmark showed NO_MEANINGFUL_GAIN — confirm fix is justified (e.g., pure maintainability refactor)")

    if vetoes:
        status = "VETOED"
    elif weighted_score >= threshold:
        status = "LOCKED_WINNER"
    else:
        status = "BELOW_THRESHOLD"

    return {
        "name": c["name"],
        "layer": c["layer"].strip().lower(),
        "task_type": task_type,
        "benchmark_verdict": bv,
        "evidence_command": c["evidence_command"].strip(),
        "weighted_score": weighted_score,
        "status": status,
        "vetoes": vetoes,
        "warnings": warnings,
    }


def evaluate_file(path: str, threshold: float = 90.0, benchmark_diff_path: Optional[str] = None) -> int:
    try:
        with open(path, "r", encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, json.JSONDecodeError) as exc:
        print(json.dumps({"verdict": "INVALID_INPUT", "errors": [str(exc)]}, indent=2), file=sys.stderr)
        return 1

    benchmark_diff: Optional[Dict[str, Any]] = None
    if benchmark_diff_path:
        try:
            with open(benchmark_diff_path, "r", encoding="utf-8") as bf:
                loaded = json.load(bf)
            if not isinstance(loaded, dict) or "verdict" not in loaded:
                print(json.dumps({"verdict": "INVALID_INPUT", "errors": ["benchmark-diff file must be a benchmark_diff.py JSON object with 'verdict'"]}, indent=2), file=sys.stderr)
                return 1
            benchmark_diff = loaded
        except (OSError, json.JSONDecodeError) as exc:
            print(json.dumps({"verdict": "INVALID_INPUT", "errors": [f"Failed to read benchmark-diff: {exc}"]}, indent=2), file=sys.stderr)
            return 1

    errors = validate_candidates(data)
    if errors:
        print(json.dumps({"verdict": "INVALID_INPUT", "errors": errors}, indent=2), file=sys.stderr)
        return 1

    results = [evaluate_candidate(c, threshold, benchmark_diff) for c in data]
    results.sort(key=lambda r: (len(r["vetoes"]) == 0, r["weighted_score"]), reverse=True)

    global_warnings: List[str] = []
    layers_present = {r["layer"] for r in results}
    if len(results) >= 2 and len(layers_present) < 2:
        global_warnings.append(
            "ORTHOGONALITY_WARNING: all candidates share the same layer; include distinct tactical/structural/breakthrough approaches."
        )

    eligible = [r for r in results if r["status"] == "LOCKED_WINNER"]
    winner = eligible[0] if eligible else None
    verdict = "PROCEED_TO_FINALIZE" if winner else "TRIGGER_REANALYSIS_LOOP"

    print(
        json.dumps(
            {
                "verdict": verdict,
                "threshold": threshold,
                "benchmark_diff_checked": benchmark_diff_path is not None,
                "winner": winner,
                "global_warnings": global_warnings,
                "all": results,
            },
            indent=2,
        )
    )
    return 0 if winner else 2


def main() -> int:
    parser = argparse.ArgumentParser(description="Score orthogonal candidates with Hard Veto Gates.")
    parser.add_argument("input", help="Path to candidates_eval.json")
    parser.add_argument("--threshold", type=float, default=90.0, help="Minimum weighted score (default: 90.0)")
    parser.add_argument("--benchmark-diff", help="Optional path to benchmark_diff.py output JSON for cross-verification")
    args = parser.parse_args()
    if not (0.0 < args.threshold <= 100.0):
        print(json.dumps({"verdict": "INVALID_INPUT", "errors": ["threshold must be in (0, 100]"]}, indent=2), file=sys.stderr)
        return 1
    return evaluate_file(args.input, args.threshold, args.benchmark_diff)


if __name__ == "__main__":
    sys.exit(main())
