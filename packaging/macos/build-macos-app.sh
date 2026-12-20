#!/usr/bin/env bash
# Build native Pistachio.app + drag-to-Applications .dmg + .zip for macOS.
#
# Usage:
#   ./packaging/macos/build-macos-app.sh \
#     --binary target/release/pistachio \
#     --version 1.0.0 \
#     --arch arm64 \
#     --out-dir dist/macos
#
# Optional signing & notarization environment variables:
#   APPLE_SIGNING_IDENTITY        e.g. "Developer ID Application: ..." (defaults to ad-hoc "-")
#   APPLE_ID                      Apple ID email for notarytool (optional)
#   APPLE_TEAM_ID                 Apple Developer Team ID (optional)
#   APPLE_APP_SPECIFIC_PASSWORD   App-specific password for notarytool (optional)
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
BINARY_PATH="${ROOT_DIR}/target/release/pistachio"
VERSION=""
ARCH="$(uname -m)"
OUT_DIR="${ROOT_DIR}/dist/macos"
ICON_SRC="${ROOT_DIR}/docs/assets/app-icon.png"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --binary) BINARY_PATH="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    --arch) ARCH="$2"; shift 2 ;;
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    --icon) ICON_SRC="$2"; shift 2 ;;
    *) echo "Unknown flag: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "${VERSION}" ]]; then
  VERSION="$(grep -m1 '^version = ' "${ROOT_DIR}/Cargo.toml" | sed -E 's/version = "([^"]+)"/\1/')"
fi

if [[ ! -f "${BINARY_PATH}" ]]; then
  echo "ERROR: Rust binary not found at ${BINARY_PATH}. Build it first (cargo build --release)." >&2
  exit 1
fi

case "${ARCH}" in
  arm64|aarch64)
    SWIFT_TARGET="arm64-apple-macos13.0"
    DMG_ARCH="arm64"
    ;;
  x86_64)
    SWIFT_TARGET="x86_64-apple-macos13.0"
    DMG_ARCH="x86_64"
    ;;
  *)
    echo "Unsupported macOS arch: ${ARCH}" >&2
    exit 1
    ;;
esac

WORK_DIR="$(mktemp -d /tmp/pistachio-macos-build.XXXXXX)"
trap 'rm -rf "${WORK_DIR}"' EXIT

mkdir -p "${OUT_DIR}"
APP_BUNDLE="${OUT_DIR}/Pistachio.app"
rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

echo "==> Building Pistachio.app v${VERSION} (${DMG_ARCH})"

# 1. Render Info.plist
sed "s/__VERSION__/${VERSION}/g" "${ROOT_DIR}/packaging/macos/Info.plist.template" \
  > "${APP_BUNDLE}/Contents/Info.plist"

# 2. Build native .icns icon from PNG (standard Apple PNG-backed ICNS container)
if [[ -f "${ICON_SRC}" ]]; then
  ICONSET="${WORK_DIR}/Pistachio.iconset"
  mkdir -p "${ICONSET}"
  for sz in 16 32 64 128 256 512 1024; do
    sips -s format png -z "${sz}" "${sz}" "${ICON_SRC}" --out "${ICONSET}/icon_${sz}.png" >/dev/null
  done
  python3 - "${ICONSET}" "${APP_BUNDLE}/Contents/Resources/Pistachio.icns" <<'PY'
import os, struct, sys

iconset_dir, out_path = sys.argv[1], sys.argv[2]
# Standard Apple PNG-backed ICNS OSType chunks (supported macOS 10.7+)
entries = [
    (b"icp4", "icon_16.png"),
    (b"icp5", "icon_32.png"),
    (b"ic11", "icon_32.png"),
    (b"icp6", "icon_64.png"),
    (b"ic12", "icon_64.png"),
    (b"ic07", "icon_128.png"),
    (b"ic13", "icon_256.png"),
    (b"ic08", "icon_256.png"),
    (b"ic14", "icon_512.png"),
    (b"ic09", "icon_512.png"),
    (b"ic10", "icon_1024.png"),
]
chunks = []
for ostype, fname in entries:
    with open(os.path.join(iconset_dir, fname), "rb") as f:
        data = f.read()
    chunks.append(ostype + struct.pack(">I", len(data) + 8) + data)
body = b"".join(chunks)
with open(out_path, "wb") as f:
    f.write(b"icns" + struct.pack(">I", len(body) + 8) + body)
PY
else
  echo "WARN: ${ICON_SRC} not found; building without custom .icns icon"
fi

# 3. Compile native Swift desktop wrapper
mkdir -p "${WORK_DIR}/module-cache"
swiftc -O \
  -module-cache-path "${WORK_DIR}/module-cache" \
  -target "${SWIFT_TARGET}" \
  -framework Cocoa \
  -framework WebKit \
  "${ROOT_DIR}/packaging/macos/PistachioApp.swift" \
  -o "${APP_BUNDLE}/Contents/MacOS/Pistachio"

# 4. Embed the compiled Rust pistachio CLI/server binary inside Resources/
cp "${BINARY_PATH}" "${APP_BUNDLE}/Contents/Resources/pistachio"
chmod +x "${APP_BUNDLE}/Contents/Resources/pistachio"

# 5. Sign app bundle (Developer ID if configured, otherwise ad-hoc)
SIGN_ID="${APPLE_SIGNING_IDENTITY:--}"
if [[ "${SIGN_ID}" == "-" ]]; then
  echo "==> Code-signing Pistachio.app (ad-hoc)"
  codesign --force --deep --sign - "${APP_BUNDLE}"
else
  echo "==> Code-signing Pistachio.app with Developer ID"
  codesign --force --deep --options runtime --timestamp --sign "${SIGN_ID}" "${APP_BUNDLE}"
fi

# 6. Create .zip archive
ZIP_PATH="${OUT_DIR}/Pistachio-v${VERSION}-macos-${DMG_ARCH}.zip"
rm -f "${ZIP_PATH}"
ditto -c -k --keepParent "${APP_BUNDLE}" "${ZIP_PATH}"

# 7. Create drag-to-Applications .dmg image
DMG_STAGE="${WORK_DIR}/dmg-stage"
mkdir -p "${DMG_STAGE}"
cp -R "${APP_BUNDLE}" "${DMG_STAGE}/Pistachio.app"
ln -s /Applications "${DMG_STAGE}/Applications"

DMG_PATH="${OUT_DIR}/Pistachio-v${VERSION}-macos-${DMG_ARCH}.dmg"
rm -f "${DMG_PATH}"
hdiutil create \
  -volname "Pistachio v${VERSION}" \
  -srcfolder "${DMG_STAGE}" \
  -ov \
  -format UDZO \
  "${DMG_PATH}" >/dev/null

# 8. Optional Apple notarization when credentials are supplied
if [[ "${SIGN_ID}" != "-" && -n "${APPLE_ID:-}" && -n "${APPLE_TEAM_ID:-}" && -n "${APPLE_APP_SPECIFIC_PASSWORD:-}" ]]; then
  echo "==> Submitting DMG for Apple notarization"
  xcrun notarytool submit "${DMG_PATH}" \
    --apple-id "${APPLE_ID}" \
    --team-id "${APPLE_TEAM_ID}" \
    --password "${APPLE_APP_SPECIFIC_PASSWORD}" \
    --wait
  xcrun stapler staple "${DMG_PATH}"
fi

echo "==> Built macOS artifacts:"
ls -lh "${ZIP_PATH}" "${DMG_PATH}"
