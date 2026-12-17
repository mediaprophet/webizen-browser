#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0-dev}"
ARCH="${2:-$(uname -m)}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist"

echo "==> Building Webizen Browser ${VERSION} for macOS (${ARCH})..."
cd "${REPO_ROOT}"

cargo build --release -p webizen-browser-app
cargo build --release --manifest-path workers/chora-2d-worker/Cargo.toml

APP_BIN="${REPO_ROOT}/target/release/webizen-browser"
WORKER_BIN="${REPO_ROOT}/workers/chora-2d-worker/target/release/chora-2d-worker"

mkdir -p "${DIST_DIR}"

APP_BUNDLE="${DIST_DIR}/Webizen Browser.app"
rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

install -m 0755 "${APP_BIN}" "${APP_BUNDLE}/Contents/MacOS/webizen-browser"
install -m 0755 "${WORKER_BIN}" "${APP_BUNDLE}/Contents/MacOS/chora-2d-worker"
sed "s|0.1.0-dev|${VERSION}|g" "${REPO_ROOT}/packaging/macos/Info.plist" > "${APP_BUNDLE}/Contents/Info.plist"
install -m 0644 "${REPO_ROOT}/packaging/icons/webizen-browser.svg" "${APP_BUNDLE}/Contents/Resources/webizen-browser.svg"
install -m 0644 "${REPO_ROOT}/LICENSE" "${APP_BUNDLE}/Contents/Resources/LICENSE"

# Portable .zip of Webizen Browser.app
ZIP_OUT="${DIST_DIR}/Webizen-Browser-${VERSION}-macos-${ARCH}.zip"
rm -f "${ZIP_OUT}"
(cd "${DIST_DIR}" && ditto -c -k --sequesterRsrc --keepParent "Webizen Browser.app" "$(basename "${ZIP_OUT}")")
echo "==> Built macOS app zip: ${ZIP_OUT}"

# Native .dmg drag-to-Applications installer
DMG_STAGE="${DIST_DIR}/dmg-stage"
rm -rf "${DMG_STAGE}"
mkdir -p "${DMG_STAGE}"
cp -R "${APP_BUNDLE}" "${DMG_STAGE}/"
ln -s /Applications "${DMG_STAGE}/Applications"

DMG_OUT="${DIST_DIR}/Webizen-Browser-${VERSION}-macos-${ARCH}.dmg"
rm -f "${DMG_OUT}"
hdiutil create \
  -volname "Webizen Browser ${VERSION}" \
  -srcfolder "${DMG_STAGE}" \
  -ov -format UDZO \
  "${DMG_OUT}"
rm -rf "${DMG_STAGE}"
echo "==> Built macOS DMG installer: ${DMG_OUT}"

(cd "${DIST_DIR}" && shasum -a 256 "$(basename "${DMG_OUT}")" "$(basename "${ZIP_OUT}")" > "SHA256SUMS-macos-${ARCH}.txt")
cat "${DIST_DIR}/SHA256SUMS-macos-${ARCH}.txt"
