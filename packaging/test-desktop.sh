#!/bin/bash
set -eu
profile=$(mktemp -d /tmp/whatsapp-test.XXXXXXXX)
trap 'rm -rf "$profile"' EXIT
export XDG_CONFIG_HOME="$profile/config" XDG_DATA_HOME="$profile/data" XDG_CACHE_HOME="$profile/cache"
if [[ -n "${WAYLAND_DISPLAY:-}" && "$WAYLAND_DISPLAY" != /* ]]; then
    export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
fi
export XDG_RUNTIME_DIR="$profile/run" GTK_A11Y=none
mkdir -m700 "$XDG_RUNTIME_DIR"
dbus-run-session -- cargo test --locked --release desktop -- --ignored --nocapture
