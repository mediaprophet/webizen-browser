#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0-dev}"
ARCH="${2:-amd64}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist"

echo "==> Building Webizen Browser ${VERSION} for Linux (${ARCH})..."
cd "${REPO_ROOT}"

cargo build --release -p webizen-browser-app
cargo build --release --manifest-path workers/chora-2d-worker/Cargo.toml

APP_BIN="${REPO_ROOT}/target/release/webizen-browser"
WORKER_BIN="${REPO_ROOT}/workers/chora-2d-worker/target/release/chora-2d-worker"

if [[ ! -x "${APP_BIN}" ]]; then
  echo "ERROR: missing ${APP_BIN}" >&2
  exit 1
fi
if [[ ! -x "${WORKER_BIN}" ]]; then
  echo "ERROR: missing ${WORKER_BIN}" >&2
  exit 1
fi

mkdir -p "${DIST_DIR}"

# ---------------------------------------------------------------------------
# 1. Debian / Ubuntu .deb Installer Package
# ---------------------------------------------------------------------------
DEB_STAGE="${DIST_DIR}/deb-stage"
rm -rf "${DEB_STAGE}"
mkdir -p \
  "${DEB_STAGE}/DEBIAN" \
  "${DEB_STAGE}/usr/lib/webizen-browser" \
  "${DEB_STAGE}/usr/bin" \
  "${DEB_STAGE}/usr/share/applications" \
  "${DEB_STAGE}/usr/share/icons/hicolor/scalable/apps" \
  "${DEB_STAGE}/usr/share/doc/webizen-browser"

install -m 0755 "${APP_BIN}" "${DEB_STAGE}/usr/lib/webizen-browser/webizen-browser"
install -m 0755 "${WORKER_BIN}" "${DEB_STAGE}/usr/lib/webizen-browser/chora-2d-worker"
ln -sf /usr/lib/webizen-browser/webizen-browser "${DEB_STAGE}/usr/bin/webizen-browser"
install -m 0644 "${REPO_ROOT}/packaging/linux/webizen-browser.desktop" \
  "${DEB_STAGE}/usr/share/applications/webizen-browser.desktop"
install -m 0644 "${REPO_ROOT}/packaging/icons/webizen-browser.svg" \
  "${DEB_STAGE}/usr/share/icons/hicolor/scalable/apps/webizen-browser.svg"
install -m 0644 "${REPO_ROOT}/LICENSE" \
  "${DEB_STAGE}/usr/share/doc/webizen-browser/copyright"

# Debian version must start with a digit; replace '-' with '~' for prerelease ordering.
DEB_VERSION="${VERSION//-/\~}"
INSTALLED_KB="$(du -sk "${DEB_STAGE}/usr" | awk '{print $1}')"

cat > "${DEB_STAGE}/DEBIAN/control" <<EOF
Package: webizen-browser
Version: ${DEB_VERSION}
Section: web
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_KB}
Maintainer: Timothy Charles Holborn <timothy.holborn@gmail.com>
Homepage: https://github.com/mediaprophet/webizen-browser
Description: Webizen Dual-Stack Native Browser (Chora 2D Web + QualiaDB 3D Worlds)
 Dual-stack native desktop browser built on Aether native GUI, Etalon GPU,
 clean-room Chora 2D web worker, QualiaDB/VibeScript 3D worlds, Place Studio,
 Scenario Studio, local Etalon .p64 LLM bridge, Solid LDP/WAC, and QECP .qap
 extensions. Licensed under CC-BY-NC-ND-4.0.
EOF

cat > "${DEB_STAGE}/DEBIAN/postinst" <<'EOF'
#!/usr/bin/env bash
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 0755 "${DEB_STAGE}/DEBIAN/postinst"

DEB_OUT="${DIST_DIR}/webizen-browser_${VERSION}_linux_${ARCH}.deb"
dpkg-deb --build --root-owner-group "${DEB_STAGE}" "${DEB_OUT}"
rm -rf "${DEB_STAGE}"
echo "==> Built Debian installer: ${DEB_OUT}"

# ---------------------------------------------------------------------------
# 2. Portable Linux .tar.gz Bundle (with user-local install.sh)
# ---------------------------------------------------------------------------
TAR_NAME="webizen-browser-${VERSION}-linux-${ARCH}"
TAR_STAGE="${DIST_DIR}/${TAR_NAME}"
rm -rf "${TAR_STAGE}"
mkdir -p "${TAR_STAGE}"

install -m 0755 "${APP_BIN}" "${TAR_STAGE}/webizen-browser"
install -m 0755 "${WORKER_BIN}" "${TAR_STAGE}/chora-2d-worker"
install -m 0644 "${REPO_ROOT}/packaging/linux/webizen-browser.desktop" "${TAR_STAGE}/webizen-browser.desktop"
install -m 0644 "${REPO_ROOT}/packaging/icons/webizen-browser.svg" "${TAR_STAGE}/webizen-browser.svg"
install -m 0644 "${REPO_ROOT}/LICENSE" "${TAR_STAGE}/LICENSE"

cat > "${TAR_STAGE}/install-user.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_DIR="${HOME}/.local/lib/webizen-browser"
BIN_DIR="${HOME}/.local/bin"
DESKTOP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"

mkdir -p "${APP_DIR}" "${BIN_DIR}" "${DESKTOP_DIR}" "${ICON_DIR}"
install -m 0755 "${SCRIPT_DIR}/webizen-browser" "${APP_DIR}/webizen-browser"
install -m 0755 "${SCRIPT_DIR}/chora-2d-worker" "${APP_DIR}/chora-2d-worker"
ln -sf "${APP_DIR}/webizen-browser" "${BIN_DIR}/webizen-browser"
install -m 0644 "${SCRIPT_DIR}/webizen-browser.svg" "${ICON_DIR}/webizen-browser.svg"
sed "s|Exec=/usr/bin/webizen-browser|Exec=${BIN_DIR}/webizen-browser|g" \
  "${SCRIPT_DIR}/webizen-browser.desktop" > "${DESKTOP_DIR}/webizen-browser.desktop"
echo "Installed Webizen Browser to ${APP_DIR} (launcher: ${BIN_DIR}/webizen-browser)"
EOF
chmod 0755 "${TAR_STAGE}/install-user.sh"

TAR_OUT="${DIST_DIR}/${TAR_NAME}.tar.gz"
tar -C "${DIST_DIR}" -czf "${TAR_OUT}" "${TAR_NAME}"
rm -rf "${TAR_STAGE}"
echo "==> Built portable tarball: ${TAR_OUT}"

(cd "${DIST_DIR}" && sha256sum "$(basename "${DEB_OUT}")" "$(basename "${TAR_OUT}")" > "SHA256SUMS-linux-${ARCH}.txt")
cat "${DIST_DIR}/SHA256SUMS-linux-${ARCH}.txt"
