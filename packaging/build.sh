#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release
id=io.github.SeanCreations15.WhatsAppLinux
mkdir -p dist
root=$(mktemp -d target/WhatsApp.XXXXXX)
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
install -Dm755 target/release/whatsapp-linux "$root/usr/bin/whatsapp-linux"
install -Dm755 packaging/AppRun "$root/AppRun"
install -Dm644 "packaging/$id.desktop" "$root/$id.desktop"
install -Dm644 assets/icon.png "$root/$id.png"
install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/512x512/apps/$id.png"
install -Dm644 LICENSE "$root/usr/share/licenses/whatsapp-linux/LICENSE"
version=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
out="WhatsApp-Linux-Rust-$version-x86_64.AppImage"
args=()
if [[ -f target/runtime-x86_64 ]]; then args+=(--runtime-file target/runtime-x86_64); fi
ARCH=x86_64 "${APPIMAGETOOL:-appimagetool}" --appimage-extract-and-run -n "${args[@]}" "$root" "dist/$out"
(cd dist && sha256sum "$out" > SHA256SUMS)
