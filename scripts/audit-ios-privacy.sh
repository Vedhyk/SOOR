#!/bin/bash
# Gate the generated public target graph and, unless explicitly source-only, its built app.
set -euo pipefail
# Synced build trees and source archives need no Git metadata to run the gate.
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
# Structural check for every PrivacyInfo.xcprivacy under ios/ (TN3181 / ITMS-91064).
python3 -I - "$root" <<'PY'
import pathlib, plistlib, sys

root = pathlib.Path(sys.argv[1])
manifests = sorted((root / "ios").rglob("PrivacyInfo.xcprivacy"))
if not manifests:
    raise SystemExit("FAIL: no PrivacyInfo.xcprivacy found under ios/")

errors = []
for path in manifests:
    rel = path.relative_to(root)
    raw = path.read_bytes()
    if b"<?xml" not in raw[:64] and b"<plist" not in raw[:256]:
        errors.append(f"{rel}: not an XML plist")
        continue
    try:
        data = plistlib.loads(raw, fmt=plistlib.FMT_XML)
    except Exception as exc:
        errors.append(f"{rel}: invalid XML plist ({exc})")
        continue
    if not isinstance(data, dict):
        errors.append(f"{rel}: top-level plist must be a dict")
        continue

    tracking = data.get("NSPrivacyTracking")
    if not isinstance(tracking, bool):
        errors.append(f"{rel}: NSPrivacyTracking must be a bool")
    elif tracking:
        domains = data.get("NSPrivacyTrackingDomains")
        if (
            not isinstance(domains, list)
            or not domains
            or not all(isinstance(d, str) and d.strip() for d in domains)
        ):
            errors.append(f"{rel}: NSPrivacyTracking=true requires non-empty NSPrivacyTrackingDomains list of strings")

    api_types = data.get("NSPrivacyAccessedAPITypes")
    if not isinstance(api_types, list):
        errors.append(f"{rel}: NSPrivacyAccessedAPITypes must be a list")
    else:
        for idx, entry in enumerate(api_types):
            if not isinstance(entry, dict):
                errors.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}] must be a dict")
                continue
            api_type = entry.get("NSPrivacyAccessedAPIType")
            if not isinstance(api_type, str) or not api_type.strip():
                errors.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}].NSPrivacyAccessedAPIType must be a non-empty string")
            reasons = entry.get("NSPrivacyAccessedAPITypeReasons")
            if (
                not isinstance(reasons, list)
                or not reasons
                or not all(isinstance(r, str) and r.strip() for r in reasons)
            ):
                errors.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}].NSPrivacyAccessedAPITypeReasons must be a non-empty list of strings")

    collected = data.get("NSPrivacyCollectedDataTypes")
    if not isinstance(collected, list) or not all(isinstance(e, dict) for e in collected):
        errors.append(f"{rel}: NSPrivacyCollectedDataTypes must be a list of dicts")

if errors:
    for err in errors:
        print(f"FAIL: {err}", file=sys.stderr)
    raise SystemExit(1)
print(f"PASS: PrivacyInfo.xcprivacy structure valid ({len(manifests)} manifests)")
PY
python3 -I "$root/scripts/audit-ios-privacy.py" "$root" "$@"
