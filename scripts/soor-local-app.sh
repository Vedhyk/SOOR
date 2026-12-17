#!/bin/bash
# Build a self-contained local desktop bundle, without installing a driver,
# changing login items or touching any installed application.
set -euo pipefail
cd "$(dirname "$0")/.."
export SCRAWL_HELPER_PLIST="$PWD/packaging/macos/scrawl-helper-Info.plist"
if (( $(xcrun --show-sdk-version | cut -d. -f1) < 26 )); then
  scripts/sdk15-build.sh
else
  HEX_LOCAL_BUILD=1 cargo build --locked --bin soor
fi
bundle="$PWD/target/app/SOOR.app"
stage=$(mktemp -d "$PWD/target/soor-package.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/SOOR.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$stage/AppIcon.iconset"
cp app/Info.plist "$app/Contents/"
cp LICENSE THIRD_PARTY_NOTICES.md "$app/Contents/Resources/"
cp resources/fonts/*txt "$app/Contents/Resources/"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=""
    if [[ "$scale" = 2 ]]; then suffix="@2x"; fi
    sips -s format png -z "$((size * scale))" "$((size * scale))" assets/icons/soor.jpeg \
      --out "$stage/AppIcon.iconset/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
iconutil -c icns "$stage/AppIcon.iconset" -o "$app/Contents/Resources/AppIcon.icns"
for binary in soor scrawl-helper; do
  dest="$app/Contents/MacOS/$binary"
  cp "target/debug/$binary" "$dest"
  strip -x "$dest"
  codesign -f -s - "$dest"
done
# Install the opt-in interactive CLI companion inside the local Mac bundle.
SOOR_DRAFT_ICON="$app/Contents/Resources/AppIcon.icns" tools/soor-draft/build-mac.sh
mkdir -p "$app/Contents/Helpers"
ditto "$PWD/target/app/SOOR Draft.app" "$app/Contents/Helpers/SOOR Draft.app"
codesign -f -s - --entitlements .github/release/hex.entitlements "$app"
codesign --verify --deep --strict "$app"
mkdir -p "$(dirname "$bundle")"
if [[ -e "$bundle" ]]; then mv "$bundle" "$stage/previous.app"; fi
mv "$app" "$bundle"
"$bundle/Contents/MacOS/soor" --version
echo "$bundle"
