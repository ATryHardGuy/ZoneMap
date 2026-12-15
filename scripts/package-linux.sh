#!/usr/bin/env bash
set -euo pipefail

APP_NAME="ZoneMap"
BIN_NAME="zonemap"
VERSION="${1:-0.1.0}"

ARCH="$(uname -m)"
STAGE_DIR="dist/linux-${ARCH}/${BIN_NAME}-${VERSION}-linux-${ARCH}"
TAR_PATH="dist/linux-${ARCH}/${BIN_NAME}-${VERSION}-linux-${ARCH}.tar.gz"

cargo build --release --bin "${BIN_NAME}"

rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"

cp "target/release/${BIN_NAME}" "${STAGE_DIR}/${BIN_NAME}"
chmod +x "${STAGE_DIR}/${BIN_NAME}"

if [ -f "assets/zonemap.png" ]; then
  cp "assets/zonemap.png" "${STAGE_DIR}/zonemap.png"
fi

cat > "${STAGE_DIR}/zonemap.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_NAME}
Comment=Live Wi-Fi Link, Latency & Tactical Floorplan HUD
Exec=${BIN_NAME}
Icon=zonemap
Terminal=false
Categories=Network;Utility;
EOF

tar -C "dist/linux-${ARCH}" -czf "${TAR_PATH}" "${BIN_NAME}-${VERSION}-linux-${ARCH}"

echo "Created archive: ${TAR_PATH}"