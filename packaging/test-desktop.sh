#!/bin/bash
set -eu
profile=$(mktemp -d /tmp/whatsapp-test.XXXXXXXX)
cleanup() {
    # Give the session's document portal time to unmount its FUSE directory.
    for i in {1..50}; do
        if ! mountpoint -q "$profile/run/doc" && rm -rf --one-file-system "$profile" 2>/dev/null; then
            return 0
        fi
        sleep 0.1
    done
    echo "Could not clean up test profile $profile" >&2
    return 1
}
trap cleanup EXIT
if [[ -n "${WHATSAPP_CHECK_LOGIN:-}" ]]; then
    unset WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS
fi
export XDG_CONFIG_HOME="$profile/config" XDG_DATA_HOME="$profile/data" XDG_CACHE_HOME="$profile/cache"
if [[ -n "${WAYLAND_DISPLAY:-}" && "$WAYLAND_DISPLAY" != /* ]]; then
    export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
fi
export XDG_RUNTIME_DIR="$profile/run" GTK_A11Y=none
mkdir -m700 "$XDG_RUNTIME_DIR"
dbus-run-session -- cargo test --locked --release desktop -- --ignored --nocapture
