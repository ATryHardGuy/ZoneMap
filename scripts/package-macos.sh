#!/usr/bin/env bash
set -euo pipefail

APP_NAME="ZoneMap"
BIN_NAME="zonemap"
BUNDLE_ID="com.marcusmoton.zonemap"
VERSION="${1:-0.1.0}"

ARCH="$(uname -m)"
DIST_DIR="dist/macos-${ARCH}"
APP_DIR="${DIST_DIR}/${APP_NAME}.app"
ZIP_PATH="${DIST_DIR}/${APP_NAME}-${VERSION}-macos-${ARCH}.zip"

cargo build --release --bin "${BIN_NAME}"

rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp "target/release/${BIN_NAME}" "${APP_DIR}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_DIR}/Contents/MacOS/${BIN_NAME}"

if [ -f "assets/${APP_NAME}.icns" ]; then
  cp "assets/${APP_NAME}.icns" "${APP_DIR}/Contents/Resources/${APP_NAME}.icns"
fi

cat > "${APP_DIR}/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>${BIN_NAME}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSLocationWhenInUseUsageDescription</key>
  <string>ZoneMap uses Location permission when requested to read Wi-Fi link and scan metadata on macOS.</string>
PLIST

if [ -f "assets/${APP_NAME}.icns" ]; then
  cat >> "${APP_DIR}/Contents/Info.plist" <<PLIST
  <key>CFBundleIconFile</key>
  <string>${APP_NAME}</string>
PLIST
fi

cat >> "${APP_DIR}/Contents/Info.plist" <<PLIST
</dict>
</plist>
PLIST

codesign --force --deep --sign - "${APP_DIR}"

rm -f "${ZIP_PATH}"
ditto -c -k --sequesterRsrc --keepParent "${APP_DIR}" "${ZIP_PATH}"

echo "Built bundle: ${APP_DIR}"
echo "Created archive: ${ZIP_PATH}"
