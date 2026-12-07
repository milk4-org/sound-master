#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
SYSTEMD_DIR="${HOME}/.config/systemd/user"

CLEAN=false
if [ "${1:-}" = "--clean" ]; then
    CLEAN=true
fi

echo "==> Building Sound Master (release mode with SIMD optimizations)..."
cargo build --release --workspace --manifest-path "${ROOT_DIR}/Cargo.toml"

mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}" "${SYSTEMD_DIR}"

echo "==> Installing binaries to ${BIN_DIR}..."
install -Dm755 "${ROOT_DIR}/target/release/sound-masterd" "${BIN_DIR}/sound-masterd"
install -Dm755 "${ROOT_DIR}/target/release/sound-master-ui" "${BIN_DIR}/sound-master-ui"
install -Dm755 "${ROOT_DIR}/target/release/sound-master-ctl" "${BIN_DIR}/sound-master-ctl"

echo "==> Installing icons and desktop entry..."
install -Dm644 "${ROOT_DIR}/packaging/icons/sound-master.svg" "${ICON_DIR}/sound-master.svg"
install -Dm644 "${ROOT_DIR}/packaging/icons/sound-master-muted.svg" "${ICON_DIR}/sound-master-muted.svg"
sed -e "s|^Exec=sound-master-ui|Exec=${BIN_DIR}/sound-master-ui|" \
    -e "s|^Icon=sound-master|Icon=${ICON_DIR}/sound-master.svg|" \
    "${ROOT_DIR}/packaging/sound-master.desktop" > "${APP_DIR}/sound-master.desktop"

update-desktop-database "${APP_DIR}" 2>/dev/null || true
gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true

echo "==> Installing and enabling systemd user service..."
sed "s|^ExecStart=/usr/bin/sound-masterd|ExecStart=${BIN_DIR}/sound-masterd|" \
    "${ROOT_DIR}/packaging/sound-masterd.service" > "${SYSTEMD_DIR}/sound-masterd.service"

systemctl --user daemon-reload
systemctl --user enable sound-masterd.service
systemctl --user restart sound-masterd.service

if [ "${CLEAN}" = true ]; then
    echo "==> Cleaning Cargo build artifacts..."
    cargo clean --manifest-path "${ROOT_DIR}/Cargo.toml"
fi

echo ""
echo "Sound Master installed successfully!"
echo "  - Daemon: running via systemd --user (auto-starts on login)"
echo "  - Launcher: Sound Master is now available in your application menu"
echo "  - CLI: sound-master-ctl status"
