#!/usr/bin/env python3
"""Opt-in SOOR store-readiness gate (zero external dependencies, stdlib only)."""
import argparse
import pathlib
import plistlib
import struct
import sys
import xml.etree.ElementTree as ET

ANDROID_NS = "{http://schemas.android.com/apk/res/android}"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
PNG_COLOR_TYPES = {
    0: ("grayscale", False),
    2: ("24-bit RGB", False),
    3: ("indexed", False),
    4: ("grayscale+alpha", True),
    6: ("RGBA", True),
}


def check_privacy_manifests(root: pathlib.Path, failures: list[str]) -> None:
    manifests = sorted(root.glob("ios/*/PrivacyInfo.xcprivacy"))
    if not manifests:
        failures.append("No ios/*/PrivacyInfo.xcprivacy files found")
        return
    for path in manifests:
        rel = path.relative_to(root)
        raw = path.read_bytes()
        try:
            data = plistlib.loads(raw, fmt=plistlib.FMT_XML)
        except Exception as exc:
            failures.append(f"{rel}: invalid XML plist ({exc})")
            continue
        if not isinstance(data, dict):
            failures.append(f"{rel}: top-level plist must be a dict")
            continue
        ok = True
        tracking = data.get("NSPrivacyTracking")
        if not isinstance(tracking, bool):
            failures.append(f"{rel}: NSPrivacyTracking must be a bool")
            ok = False
        elif tracking:
            domains = data.get("NSPrivacyTrackingDomains")
            if not isinstance(domains, list) or not domains or not all(isinstance(d, str) and d.strip() for d in domains):
                failures.append(f"{rel}: NSPrivacyTracking=true requires non-empty NSPrivacyTrackingDomains")
                ok = False
        api_types = data.get("NSPrivacyAccessedAPITypes")
        if not isinstance(api_types, list):
            failures.append(f"{rel}: NSPrivacyAccessedAPITypes must be a list")
            ok = False
        else:
            for idx, entry in enumerate(api_types):
                if not isinstance(entry, dict):
                    failures.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}] must be a dict")
                    ok = False
                    continue
                if not isinstance(entry.get("NSPrivacyAccessedAPIType"), str) or not entry["NSPrivacyAccessedAPIType"].strip():
                    failures.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}].NSPrivacyAccessedAPIType invalid")
                    ok = False
                reasons = entry.get("NSPrivacyAccessedAPITypeReasons")
                if not isinstance(reasons, list) or not reasons or not all(isinstance(r, str) and r.strip() for r in reasons):
                    failures.append(f"{rel}: NSPrivacyAccessedAPITypes[{idx}].NSPrivacyAccessedAPITypeReasons invalid")
                    ok = False
        collected = data.get("NSPrivacyCollectedDataTypes")
        if not isinstance(collected, list) or not all(isinstance(e, dict) for e in collected):
            failures.append(f"{rel}: NSPrivacyCollectedDataTypes must be a list of dicts")
            ok = False
        if ok:
            print(f"PASS: {rel} (TN3181 / ITMS-91064 structure valid)")


def check_android_manifest(root: pathlib.Path, failures: list[str]) -> None:
    manifest = root / "android/app/src/main/AndroidManifest.xml"
    rel = manifest.relative_to(root)
    if not manifest.is_file():
        failures.append(f"{rel}: file not found")
        return
    try:
        tree = ET.parse(manifest)
    except ET.ParseError as exc:
        failures.append(f"{rel}: XML parse error ({exc})")
        return
    app = tree.getroot().find("application")
    if app is None:
        failures.append(f"{rel}: missing <application> element")
        return
    for attr, expected in (("allowBackup", "false"), ("usesCleartextTraffic", "false")):
        actual = app.attrib.get(f"{ANDROID_NS}{attr}")
        if actual == expected:
            print(f"PASS: {rel} android:{attr}=\"{actual}\"")
        else:
            failures.append(f"{rel}: expected android:{attr}=\"{expected}\", got {actual!r}")


def read_png_ihdr(path: pathlib.Path) -> tuple[int, int, int, int]:
    with path.open("rb") as fh:
        header = fh.read(33)
    if len(header) < 29 or header[:8] != PNG_SIGNATURE or header[12:16] != b"IHDR":
        raise ValueError("not a valid PNG with IHDR header")
    width, height, bit_depth, color_type = struct.unpack(">IIBB", header[16:26])
    return width, height, bit_depth, color_type


def check_play_pngs(root: pathlib.Path, warnings: list[str], failures: list[str]) -> None:
    pngs = sorted(
        list(root.glob("android/play/artwork/*.png"))
        + list(root.glob("android/play/screenshots/*.png"))
    )
    if not pngs:
        warnings.append("No PNG files found under android/play/artwork/ or android/play/screenshots/")
        return
    for path in pngs:
        rel = path.relative_to(root)
        try:
            width, height, bit_depth, color_type = read_png_ihdr(path)
        except ValueError as exc:
            failures.append(f"{rel}: {exc}")
            continue
        label, has_alpha = PNG_COLOR_TYPES.get(color_type, (f"color_type={color_type}", False))
        desc = f"{width}x{height}, {label} (bit_depth={bit_depth}, color_type={color_type})"
        if has_alpha:
            msg = f"{rel}: {desc} has alpha channel; Play Store prefers opaque 24-bit RGB"
            warnings.append(msg)
            print(f"WARN: {msg}")
        else:
            print(f"PASS: {rel}: {desc}")


def check_ios_auth_notes(root: pathlib.Path) -> None:
    login_view = root / "ios/HEXMobile/Settings/SoorLoginView.swift"
    if not login_view.is_file():
        return
    text = login_view.read_text(encoding="utf-8", errors="ignore")
    uses_google = any(tok in text for tok in ("GoogleOAuth", "GIDSignIn", "GoogleSignIn", "Continue with Google"))
    has_apple_siwa = "ASAuthorizationAppleIDProvider" in text
    has_account_delete = any(tok in text.lower() for tok in ("deleteaccount", "delete account"))
    if uses_google and not has_apple_siwa:
        print(
            "INFO: ios/HEXMobile/Settings/SoorLoginView.swift uses Google Sign-In without "
            "ASAuthorizationAppleIDProvider (App Store Guideline 4.8 reminder for future App Store submission)"
        )
    if uses_google and not has_account_delete:
        print(
            "INFO: ios/HEXMobile/Settings/SoorLoginView.swift has no account deletion control "
            "(App Store Guideline 5.1.1(v) reminder for future App Store submission)"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description="SOOR store-readiness checks (stdlib only).")
    parser.add_argument("--strict", action="store_true", help="Treat warnings (e.g. PNG alpha) as failures.")
    parser.add_argument("root", nargs="?", default=str(pathlib.Path(__file__).resolve().parent.parent))
    args = parser.parse_args()
    root = pathlib.Path(args.root).resolve()

    failures: list[str] = []
    warnings: list[str] = []
    check_privacy_manifests(root, failures)
    check_android_manifest(root, failures)
    check_play_pngs(root, warnings, failures)
    check_ios_auth_notes(root)

    if failures:
        for msg in failures:
            print(f"FAIL: {msg}", file=sys.stderr)
    if args.strict and warnings:
        print(f"FAIL: --strict enabled and {len(warnings)} warning(s) reported", file=sys.stderr)
        return 1
    if failures:
        return 1
    print(f"SOOR store-readiness: OK ({len(warnings)} warning(s), 0 failure(s))")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
