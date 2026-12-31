#!/bin/bash
set -eu
profile=$(mktemp -d /tmp/whatsapp-test.XXXXXXXX)
trap 'rm -rf --one-file-system "$profile"' EXIT
# Omit service directories so a mock session cannot activate real desktop
# services or leave a document portal mounted after the test exits.
cat > "$profile/session.conf" <<'EOF'
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
if [[ -n "${WHATSAPP_CHECK_LOGIN:-}" ]]; then
    unset WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS
fi
export XDG_CONFIG_HOME="$profile/config" XDG_DATA_HOME="$profile/data" XDG_CACHE_HOME="$profile/cache"
if [[ -n "${WAYLAND_DISPLAY:-}" && "$WAYLAND_DISPLAY" != /* ]]; then
    export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
fi
export XDG_RUNTIME_DIR="$profile/run" GTK_A11Y=none
mkdir -m700 "$XDG_RUNTIME_DIR"
dbus-run-session --config-file="$profile/session.conf" -- cargo test --locked --release desktop -- --ignored --nocapture
