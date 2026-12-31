#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
id=io.github.SeanCreations15.WhatsAppLinux
share="${XDG_DATA_HOME:-$HOME/.local/share}"
app="$HOME/Applications/WhatsApp-Linux.AppImage"
(cd dist && sha256sum -c SHA256SUMS)
image=$(awk 'NR==1 {print $2}' dist/SHA256SUMS)
install -Dm755 "dist/$image" "$app.new"
mv -f "$app.new" "$app"
install -Dm644 assets/icon.png "$share/icons/hicolor/512x512/apps/$id.png"
mkdir -p "$share/applications" "$HOME/.local/bin"
ln -sfn "$app" "$HOME/.local/bin/whatsapp-linux"
escaped=$(printf '%s' "$app" | sed 's/[%]/%%/g;s/[&|\\]/\\&/g')
sed "s|^Exec=whatsapp-linux|Exec=\"$escaped\"|" "packaging/$id.desktop" > "$share/applications/$id.desktop"
# Upgrade shortcuts created by the first GTK installer without enabling autostart.
old="$HOME/Applications/WhatsApp-Linux-Rust.AppImage"
alias_path="$HOME/.local/bin/whatsapp-linux-rust"
if [[ $(readlink "$alias_path" || true) == "$old" ]]; then
    ln -sfn "$app" "$alias_path"
fi
startup="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.desktop"
if [[ -f "$startup" ]] && grep -Fq 'WhatsApp-Linux-Rust.AppImage' "$startup"; then
    sed -i -e 's/^Name=.*/Name=WhatsApp Linux/' \
        -e 's/WhatsApp-Linux-Rust\.AppImage/WhatsApp-Linux.AppImage/g' "$startup"
fi
if command -v update-desktop-database >/dev/null; then update-desktop-database "$share/applications"; fi
