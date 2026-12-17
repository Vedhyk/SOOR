#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
swift build -j 3 --disable-automatic-resolution
app="$PWD/../../target/app/SOOR Draft.app"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$bin" "$res"
cp .build/debug/SoorDraft "$bin/"
cp -Rf .build/debug/SwiftTerm_SwiftTerm.bundle "$res/"
cp -f .build/checkouts/SwiftTerm/LICENSE "$res/SwiftTerm-LICENSE.txt"
cp "${SOOR_DRAFT_ICON:-../../target/app/SOOR.app/Contents/Resources/AppIcon.icns}" "$res/"
rustc --edition=2021 -O editor.rs -o "$bin/normalize"
cat > "$res/soor-draft-editor" <<'EDITOR'
#!/bin/bash
set -eu
"$(dirname "$0")/../MacOS/normalize" "$1"
if [[ -n "${SOOR_DRAFT_PIPE:-}" ]]; then
    [[ -p "$SOOR_DRAFT_PIPE" ]] || exit 1
    { cat "$1" && printf '\0'; } > "$SOOR_DRAFT_PIPE"
    : > "$1"
elif [[ "${SOOR_DRAFT_TEST:-}" == 1 ]]; then
    /usr/bin/grep -Fxq 'ខ្មែរ SOOR ស្ត្រី' "$1"
else
    LANG=en_US.UTF-8 /usr/bin/pbcopy < "$1"
fi
EDITOR
chmod 755 "$res/soor-draft-editor"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.soor.draft</string>
<key>CFBundleName</key><string>SOOR Draft</string>
<key>CFBundleExecutable</key><string>SoorDraft</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>NSMicrophoneUsageDescription</key><string>Antigravity CLI sends your voice to Google when you start dictation.</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign -f -s - "$bin/normalize"
codesign -f -s - "$app"
codesign --verify --deep --strict "$app"
"$bin/SoorDraft" --check-bridge
echo "SOOR Draft shortcut and editor test passed."
python3 - "$bin/SoorDraft" <<'PY'
import json, select, subprocess, sys
def read(proc):
    if not select.select([proc.stdout], [], [], 6)[0]:
        raise RuntimeError("Timed out waiting for widget")
    return proc.stdout.readline().strip()

for finish in (False, True):
    with subprocess.Popen([sys.argv[1], "--check-widget"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, bufsize=0) as proc:
        assert read(proc) == b"ready"
        proc.stdin.write(b"start\n")
        assert read(proc) == b"recording"
        if finish:
            proc.stdin.write(b"stop\n")
            assert json.loads(read(proc)) == "ខ្មែរ SOOR ស្ត្រី"
        proc.stdin.close()
        assert proc.wait(timeout=5) == 0
        assert proc.stdout.read() == b""
print("SOOR widget cancel, stop and single draft handoff passed.")
PY
