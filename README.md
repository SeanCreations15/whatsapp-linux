# WhatsApp Linux

WhatsApp Linux is a secure, lightweight desktop shell around the official
[WhatsApp Web](https://web.whatsapp.com/) application, designed for Arch Linux
and KDE Plasma/Wayland. It adds a native window, tray lifecycle, persistent
linked-device login, notifications, media permissions, deep links, autostart,
and an offline recovery screen.

> **Unofficial project:** This software is not affiliated with, authorized,
> maintained, sponsored, or endorsed by WhatsApp LLC or Meta Platforms, Inc.
> WhatsApp is a trademark of WhatsApp LLC. The project uses an original icon
> and does not implement or reverse-engineer WhatsApp's private protocol.

## Install the AppImage

[Download WhatsApp Linux v0.2.4 for x86_64](https://github.com/SeanCreations15/whatsapp-linux/releases/download/v0.2.4/WhatsApp-Linux-0.2.4-x86_64.AppImage) ·
[SHA256SUMS](https://github.com/SeanCreations15/whatsapp-linux/releases/download/v0.2.4/SHA256SUMS) ·
[Latest release](https://github.com/SeanCreations15/whatsapp-linux/releases/latest)

The AppImage bundles Electron. You can install it for your account without
Node.js or root access. Save both files in the same folder, open a terminal
there, and run the following commands. Installation proceeds only if the
checksum matches.

```sh
sha256sum -c SHA256SUMS &&
  install -Dm755 WhatsApp-Linux-0.2.4-x86_64.AppImage "$HOME/Applications/WhatsApp-Linux.AppImage" &&
  "$HOME/Applications/WhatsApp-Linux.AppImage"
```

On your phone, open WhatsApp → **Linked devices → Link a device** and scan
the QR code in the desktop window.

If the AppImage cannot mount, install FUSE 2 (`sudo pacman -S fuse2` on Arch)
or run it without mounting using the command below.

```sh
"$HOME/Applications/WhatsApp-Linux.AppImage" --appimage-extract-and-run
```

### Add an application menu entry

After installation, run these commands once to add the icon, menu entry,
and a `whatsapp-linux` shortcut for shells with `~/.local/bin` on the PATH.

```sh
app="$HOME/Applications/WhatsApp-Linux.AppImage"
share="$HOME/.local/share"
base="https://raw.githubusercontent.com/SeanCreations15/whatsapp-linux/v0.2.4"
mkdir -p "$HOME/.local/bin" "$share/applications" "$share/icons/hicolor/512x512/apps"
ln -s "$app" "$HOME/.local/bin/whatsapp-linux"
curl -fsSL "$base/assets/icon.png" -o "$share/icons/hicolor/512x512/apps/whatsapp-linux.png"
curl -fsSL "$base/packaging/whatsapp-linux.desktop" |
  sed "s|^Exec=.*|Exec=\"$app\" %u|" > "$share/applications/whatsapp-linux.desktop"
```

To update, quit from the tray, download the new AppImage and its checksum
from **Latest release**, and repeat the installation with the new filename.
Keep the destination path unchanged so the menu entry keeps working.

## Features

- Persistent WhatsApp Web session in a sandboxed Electron partition
- Native tray with unread count, reload, settings, and explicit quit
- Configurable close behavior, launch at login, start hidden, and spell checking
- Selectable spelling dictionary and right-click corrections in message fields
- Camera, microphone, notifications, downloads, and PipeWire screen sharing
- `whatsapp://` deep-link and single-instance support
- Strict navigation, origin-scoped permissions, and no Node.js access from the
  remote WhatsApp page
- Remembered window geometry, maximized state, and zoom
- Offline error page with retry and diagnostics

## Appearance Studio

Open **Settings → Themes** to enable local visual customization. The studio
includes WhatsApp, Midnight, OLED, Nord, Dracula, Solarized, and Rosé Pine
presets, all of which can be edited further. Controls cover:

- Application, sidebar base, sidebar header, search/filter strip, search box,
  chat-list rows, panel, composer, text, link, selection, border, accent, and
  incoming/outgoing message colours
- Font family, custom installed font, scale, weight, line height, and letter
  spacing
- Interface density, sidebar and message width, avatar/bubble/control curves,
  borders, shadows, and message spacing
- Solid, gradient, or private local-image wallpapers with fit, position,
  opacity, blur, overlay, and pattern controls
- Translucency, panel blur, reduced motion, high contrast, grayscale avatars,
  monochrome icons, underlined links, and custom scrollbars
- Advanced CSS with basic network-resource filtering, live preview, reset, and JSON theme import/export (import custom CSS only from trusted sources)

Appearance changes apply only to this desktop client. WhatsApp can change its
web design tokens or internal markup, so very specific advanced CSS may need
maintenance after upstream interface updates.

Features available inside chats are determined by WhatsApp Web. This project
does not promise features exclusive to Meta's native Windows application.

## Development

Requires Node.js 22 or newer.

```sh
npm ci
npm run dev
```

Quality checks and builds:

```sh
npm run check
npm run test:integration
npm run build
npm run package:appimage
```

The app accepts `--hidden`, `--settings`, and `whatsapp://…` arguments:

```sh
npm start -- --hidden
whatsapp-linux 'whatsapp://send?phone=15551234567'
```

## Alternative Arch Linux package

The included `PKGBUILD` uses Arch's `electron44` runtime and builds the source
from its matching release tag. If the recipe's version has not been released yet,
use the recipe from the latest published tag. Source checksum verification is
not yet pinned; verify the release source before running this command.

```sh
makepkg -si
```

Install `pipewire` for screen sharing on Wayland. Camera and microphone access
also depend on the permissions and services configured by your desktop.

## Security model

The remote application runs with Chromium sandboxing and context isolation,
without Node integration. The preload bridge exposes nothing to remote pages;
its narrow settings and recovery API is available only to bundled `file:`
pages. Navigation and permissions are restricted to WhatsApp-owned origins.
Authentication remains inside Electron's persistent Chromium session and is
never inspected, exported, or copied into application preferences.

## License

[MIT](LICENSE)
