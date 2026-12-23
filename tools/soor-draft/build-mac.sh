#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
configuration="${SOOR_DRAFT_CONFIGURATION:-debug}"
swift build -c "$configuration" -j 3 --disable-automatic-resolution
app="${SOOR_DRAFT_DEST:-$PWD/../../target/app/SOOR Draft.app}"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$bin" "$res"
cp .build/"$configuration"/SoorDraft "$bin/"
cp -Rf .build/"$configuration"/SwiftTerm_SwiftTerm.bundle "$res/"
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
<key>NSMicrophoneUsageDescription</key><string>SOOR Signature sends your voice to Google when you start dictation.</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign -f -s - "$bin/normalize"
codesign -f -s - "$app"
codesign --verify --deep --strict "$app"
if [[ -z "${SOOR_DRAFT_DEST:-}" ]]; then
    bash check-mac.sh "$app"
fi
