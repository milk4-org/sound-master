#!/usr/bin/env bash
set -euo pipefail

REPO="milk4-org/sound-master"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
SYSTEMD_DIR="${HOME}/.config/systemd/user"

echo "==> Fetching latest Sound Master release from GitHub..."
TAG="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | grep '"tag_name":' | head -n1 | sed -E 's/.*"([^"]+)".*/\1/')"

if [ -z "${TAG}" ]; then
    echo "Error: Could not resolve latest release tag from ${REPO}." >&2
    exit 1
fi

ARCHIVE="sound-master-${TAG}-x86_64-linux.tar.gz"
URL="https://github.com/${REPO}/releases/download/${TAG}/${ARCHIVE}"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "==> Downloading ${ARCHIVE}..."
curl -fL "${URL}" -o "${TMP_DIR}/${ARCHIVE}"
tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "${TMP_DIR}"

STAGE="${TMP_DIR}/sound-master-${TAG}-x86_64-linux"
mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}" "${SYSTEMD_DIR}"

echo "==> Installing binaries to ${BIN_DIR}..."
install -Dm755 "${STAGE}/bin/sound-masterd" "${BIN_DIR}/sound-masterd"
install -Dm755 "${STAGE}/bin/sound-master-ui" "${BIN_DIR}/sound-master-ui"
install -Dm755 "${STAGE}/bin/sound-master-ctl" "${BIN_DIR}/sound-master-ctl"

echo "==> Installing icons and desktop launcher..."
install -Dm644 "${STAGE}/packaging/icons/sound-master.svg" "${ICON_DIR}/sound-master.svg"
install -Dm644 "${STAGE}/packaging/icons/sound-master-muted.svg" "${ICON_DIR}/sound-master-muted.svg"
sed -e "s|^Exec=sound-master-ui|Exec=${BIN_DIR}/sound-master-ui|" \
    -e "s|^Icon=sound-master|Icon=${ICON_DIR}/sound-master.svg|" \
    "${STAGE}/packaging/sound-master.desktop" > "${APP_DIR}/sound-master.desktop"

update-desktop-database "${APP_DIR}" 2>/dev/null || true
gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true

echo "==> Enabling systemd user service (auto-start on login)..."
sed "s|^ExecStart=/usr/bin/sound-masterd|ExecStart=${BIN_DIR}/sound-masterd|" \
    "${STAGE}/packaging/sound-masterd.service" > "${SYSTEMD_DIR}/sound-masterd.service"

systemctl --user daemon-reload
systemctl --user enable sound-masterd.service
systemctl --user restart sound-masterd.service

echo ""
echo "Sound Master ${TAG} installed!"
echo "  - Launch from your application menu or run: sound-master-ui"
echo "  - CLI control: sound-master-ctl status"
echo "  - Make sure ~/.local/bin is in your PATH."
