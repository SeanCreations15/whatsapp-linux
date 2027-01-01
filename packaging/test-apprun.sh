#!/bin/bash
# Exercise the actual packaged launcher without needing FUSE or a display.
set -euo pipefail
image=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
cd "$work"
"$image" --appimage-extract AppRun >/dev/null
mkdir -p squashfs-root/usr/bin
cat >squashfs-root/usr/bin/whatsapp-linux <<'PROBE'
#!/bin/sh
set -eu
printf '%s %s %s\n' "$GSK_RENDERER" "$WEBKIT_DISABLE_DMABUF_RENDERER" "$*"
PROBE
chmod +x squashfs-root/usr/bin/whatsapp-linux
unset GSK_RENDERER WEBKIT_DISABLE_DMABUF_RENDERER
test "$(./squashfs-root/AppRun)" = "gl 1 "
test "$(./squashfs-root/AppRun --hidden)" = "gl 1 --hidden"
test "$(GSK_RENDERER=cairo WEBKIT_DISABLE_DMABUF_RENDERER=0 ./squashfs-root/AppRun --settings)" = "cairo 0 --settings"
