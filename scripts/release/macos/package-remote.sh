#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 4 ]]; then
  echo "usage: scripts/release/macos/package-remote.sh <binary-path> <app-path> <dmg-path> <bundle-version>" >&2
  exit 2
fi

BINARY_PATH="$1"
APP_PATH="$2"
DMG_PATH="$3"
BUNDLE_VERSION="$4"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

test -f "$BINARY_PATH" || {
  echo "error: remote client binary is missing: $BINARY_PATH" >&2
  exit 1
}
case "$APP_PATH" in
  */"CodexHost Remote.app") ;;
  *) echo "error: app output must end with /CodexHost Remote.app" >&2; exit 2 ;;
esac
case "$DMG_PATH" in
  *.dmg) ;;
  *) echo "error: DMG output must end with .dmg" >&2; exit 2 ;;
esac

OUTPUT_DIRECTORY="$(dirname "$DMG_PATH")"
DMG_STAGE="$OUTPUT_DIRECTORY/.codexhost-remote-dmg-stage-$$"
ASSETS_DIR="$OUTPUT_DIRECTORY/.codexhost-remote-dmg-assets-$$"
cleanup() {
  rm -rf "$DMG_STAGE" "$ASSETS_DIR"
}
trap cleanup EXIT

CONTENTS="$APP_PATH/Contents"
RESOURCES="$CONTENTS/Resources"
rm -rf "$APP_PATH" "$DMG_STAGE"
rm -f "$DMG_PATH"
mkdir -p "$CONTENTS/MacOS" "$RESOURCES" "$OUTPUT_DIRECTORY"

cp "$BINARY_PATH" "$CONTENTS/MacOS/codexhost-remote"
chmod 755 "$CONTENTS/MacOS/codexhost-remote"

mkdir -p "$ASSETS_DIR"
node "$SCRIPT_DIR/assets.mjs" --output "$ASSETS_DIR"
mkdir -p "$ASSETS_DIR/codexhost.iconset"
for size in 16 32 128 256 512; do
  /usr/bin/sips -z "$size" "$size" "$ASSETS_DIR/codexhost-icon.png" \
    --out "$ASSETS_DIR/codexhost.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  /usr/bin/sips -z "$double" "$double" "$ASSETS_DIR/codexhost-icon.png" \
    --out "$ASSETS_DIR/codexhost.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
/usr/bin/iconutil -c icns "$ASSETS_DIR/codexhost.iconset" -o "$ASSETS_DIR/codexhost.icns"
cp "$ASSETS_DIR/codexhost.icns" "$RESOURCES/codexhost.icns"
printf 'APPL????' > "$CONTENTS/PkgInfo"

cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDisplayName</key>
  <string>CodexHost Remote</string>
  <key>CFBundleAllowMixedLocalizations</key>
  <true/>
  <key>CFBundleLocalizations</key>
  <array>
    <string>ar</string>
    <string>ca</string>
    <string>cs</string>
    <string>da</string>
    <string>de</string>
    <string>el</string>
    <string>en</string>
    <string>en-AU</string>
    <string>en-GB</string>
    <string>es</string>
    <string>es-419</string>
    <string>fi</string>
    <string>fr</string>
    <string>fr-CA</string>
    <string>he</string>
    <string>hi</string>
    <string>hr</string>
    <string>hu</string>
    <string>id</string>
    <string>it</string>
    <string>ja</string>
    <string>ko</string>
    <string>ms</string>
    <string>nl</string>
    <string>no</string>
    <string>pl</string>
    <string>pt</string>
    <string>pt-PT</string>
    <string>ro</string>
    <string>ru</string>
    <string>sk</string>
    <string>sl</string>
    <string>sv</string>
    <string>th</string>
    <string>tr</string>
    <string>uk</string>
    <string>vi</string>
    <string>zh-Hans</string>
    <string>zh-Hant</string>
    <string>zh-HK</string>
  </array>
  <key>CFBundleExecutable</key>
  <string>codexhost-remote</string>
  <key>CFBundleIconFile</key>
  <string>codexhost.icns</string>
  <key>CFBundleIdentifier</key>
  <string>com.codexhost.remote</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>CodexHost Remote</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$BUNDLE_VERSION</string>
  <key>CFBundleVersion</key>
  <string>$BUNDLE_VERSION</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>LSUIElement</key>
  <true/>
  <key>NSAppTransportSecurity</key>
  <dict>
    <key>NSAllowsLocalNetworking</key>
    <true/>
  </dict>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSLocalNetworkUsageDescription</key>
  <string>CodexHost Remote connects to your CodexHost computer on the local network.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>CodexHost Remote uses the microphone for voice input.</string>
</dict>
</plist>
PLIST

/usr/bin/plutil -lint "$CONTENTS/Info.plist" >/dev/null
SIGN_IDENTITY="${CODEXHOST_MACOS_SIGN_IDENTITY:--}"
ENTITLEMENTS_APP="$SCRIPT_DIR/entitlements-app.plist"

codesign_remote_executable() {
  local target="$1"
  if [[ "$SIGN_IDENTITY" == "-" ]]; then
    /usr/bin/codesign --force --sign - "$target"
  else
    /usr/bin/codesign --force --options runtime --timestamp --entitlements "$ENTITLEMENTS_APP" --sign "$SIGN_IDENTITY" "$target"
  fi
}

codesign_remote_executable "$CONTENTS/MacOS/codexhost-remote"
codesign_remote_executable "$APP_PATH"
/usr/bin/codesign --verify --deep --strict --verbose=2 "$APP_PATH"

mkdir -p "$DMG_STAGE"
/usr/bin/ditto "$APP_PATH" "$DMG_STAGE/CodexHost Remote.app"
/usr/bin/codesign --verify --deep --strict "$DMG_STAGE/CodexHost Remote.app"
create-dmg \
  --volname "CodexHost Remote" \
  --volicon "$RESOURCES/codexhost.icns" \
  --background "$SCRIPT_DIR/assets/installer-background.png" \
  --window-pos 200 120 \
  --window-size 800 400 \
  --icon-size 100 \
  --icon "CodexHost Remote.app" 200 190 \
  --hide-extension "CodexHost Remote.app" \
  --app-drop-link 600 185 \
  "$DMG_PATH" \
  "$DMG_STAGE" >/dev/null
/usr/bin/hdiutil verify "$DMG_PATH" >/dev/null
if [[ "$SIGN_IDENTITY" != "-" ]]; then
  /usr/bin/codesign --force --timestamp --sign "$SIGN_IDENTITY" "$DMG_PATH"
  /usr/bin/codesign --verify --verbose=2 "$DMG_PATH"
fi

test -s "$DMG_PATH" || {
  echo "error: macOS remote DMG is missing or empty: $DMG_PATH" >&2
  exit 1
}
