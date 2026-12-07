#!/usr/bin/env bash
set -euo pipefail

# Inside Flatpak, `$XDG_RUNTIME_DIR/app/$FLATPAK_ID` is shared across sandbox
# instances so `sound-masterd`, `sound-master-ui`, and `sound-master-ctl` share
# the same IPC socket.
if [ -n "${XDG_RUNTIME_DIR:-}" ] && [ -n "${FLATPAK_ID:-}" ]; then
    SOCK_DIR="${XDG_RUNTIME_DIR}/app/${FLATPAK_ID}"
    mkdir -p "${SOCK_DIR}"
    SOCK_PATH="${SOCK_DIR}/sound-master.sock"
else
    SOCK_PATH="${XDG_RUNTIME_DIR:-/tmp}/sound-master.sock"
fi

# Start the background audio daemon if it is not already reachable.
if ! /app/bin/sound-master-ctl status >/dev/null 2>&1; then
    rm -f "${SOCK_PATH}"
    /app/bin/sound-masterd --backend pipewire >/dev/null 2>&1 &
    # Wait briefly for the IPC socket so the UI connects immediately on launch.
    for _ in $(seq 1 25); do
        if [ -S "${SOCK_PATH}" ]; then
            break
        fi
        sleep 0.1
    done
fi

exec /app/bin/sound-master-ui "$@"
