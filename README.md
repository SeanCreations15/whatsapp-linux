# WhatsApp Linux

An unofficial Linux desktop client for WhatsApp Web. The desktop app uses Rust, GTK4 and WebKitGTK. Cargo handles the build. No Node.js, npm or Electron is required. WhatsApp Web still runs its own JavaScript inside WebKit.

## Install the x86_64 AppImage

Download the [x86_64 AppImage](https://github.com/SeanCreations15/whatsapp-linux/releases/download/v1.1.1/WhatsApp-Linux-1.1.1-x86_64.AppImage) and [SHA256SUMS](https://github.com/SeanCreations15/whatsapp-linux/releases/download/v1.1.1/SHA256SUMS) from [GitHub Releases](https://github.com/SeanCreations15/whatsapp-linux/releases/latest). Save both files in the same folder, then run these commands there.

```sh
sha256sum -c SHA256SUMS
chmod +x WhatsApp-Linux-1.1.1-x86_64.AppImage
./WhatsApp-Linux-1.1.1-x86_64.AppImage
```

The AppImage uses your system's GTK 4.10+, WebKitGTK 6.0 API (WebKit 2.44+), GStreamer and desktop services. Use a compatible distribution with FUSE 2 or pass `--appimage-extract-and-run` if FUSE is unavailable. A locally built image may require newer libraries than the CI build.

On your phone, open **WhatsApp → Linked devices → Link a device** and scan the QR code. WhatsApp Linux uses its own profile and leaves your previous login and settings untouched.

### Rendering on Wayland

The AppImage defaults to GTK’s OpenGL renderer and disables WebKit’s DMA-BUF renderer to prevent blank windows after starting in the tray. These settings apply only to WhatsApp Linux. The launcher respects explicit `GSK_RENDERER` and `WEBKIT_DISABLE_DMABUF_RENDERER` overrides.

## Automatic updates

Install the AppImage with `packaging/install.sh` or move the verified image to `~/Applications/WhatsApp-Linux.AppImage`. Starting with v1.1.0, this exact path enables automatic updates on x86_64 Linux. Install `curl` and keep the directory writable. AppImages elsewhere and distribution packages are left alone.

The app checks the latest stable GitHub release at startup and every 24 hours while running. In **Settings → General**, use **Check for updates now** to install a newer version or turn off **Automatically install GitHub updates** and click **Save**. A notification tells you when an update is ready. Quit with **Ctrl+Q** and reopen the app to use it. Closing to the tray keeps the current version running.

The updater downloads over HTTPS from this repository, checks the AppImage format, architecture and SHA-256 against the release's `SHA256SUMS`, then atomically replaces the installed file. This trusts the GitHub release publisher. The checksum is not an independent signature. Failed downloads leave the installed app untouched.

To roll back after an automatic update, quit the app and run the following. Disable automatic updates in Settings before restarting again if you want to stay on that version.

```sh
cd ~/Applications
mv -f WhatsApp-Linux.AppImage.previous WhatsApp-Linux.AppImage
WHATSAPP_DISABLE_AUTO_UPDATE=1 ./WhatsApp-Linux.AppImage
```

## Desktop features

- Single-instance window, remembered size, maximized state and zoom. Your compositor controls window placement.
- Tray menu, unread count, background startup, desktop notifications and optional login autostart. Tray icons need a StatusNotifier host.
- Seven theme presets, custom colours, wallpaper, fonts, chat appearance, live preview and theme import/export.
- Spell checking, downloads, external browser links and registration as a handler for `whatsapp://` links.
- Camera, microphone and screen-sharing permission prompts. Availability depends on WhatsApp Web, WebKit, codecs and desktop portals. Calls and sharing still need testing with a linked account.

Use **Ctrl+,** for settings, **Ctrl+R** to reload, **Ctrl++**, **Ctrl+-** and **Ctrl+0** for zoom, and **Ctrl+Q** to quit. The launcher accepts `--settings` and `--hidden`.

## Build and install

Use current stable Rust with Cargo, a C compiler, pkg-config and the GTK4 and WebKitGTK development libraries. On Arch or CachyOS, install the following packages. Use a portal backend for your desktop and install your preferred Hunspell dictionary.

```sh
sudo pacman -S --needed base-devel git rust gtk4 webkitgtk-6.0 gst-plugins-good gst-plugins-bad gst-libav pipewire xdg-desktop-portal hunspell-en_gb fuse2
git clone https://github.com/SeanCreations15/whatsapp-linux.git
cd whatsapp-linux
cargo build --locked --release
./target/release/whatsapp-linux
```

On Ubuntu 24.04 the build dependencies include `build-essential pkg-config libgtk-4-dev libwebkitgtk-6.0-dev`. Use a current stable Rust toolchain.

To package the local build, download the x86_64 [appimagetool AppImage](https://github.com/AppImage/appimagetool/releases) and make it executable. The [CI workflow](.github/workflows/ci.yml) includes the tool and runtime checksums used for the release.

```sh
chmod +x ~/Downloads/appimagetool-x86_64.AppImage
APPIMAGETOOL="$HOME/Downloads/appimagetool-x86_64.AppImage" packaging/build.sh
packaging/install.sh
```

The installer checks the image against `dist/SHA256SUMS` and adds **WhatsApp Linux** to your application menu. It installs `~/Applications/WhatsApp-Linux.AppImage` and a shortcut at `~/.local/bin/whatsapp-linux`. To install a release build instead, place the AppImage and SHA256SUMS into `dist/` in this checkout and run `packaging/install.sh`.

## Tests

```sh
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
packaging/test-desktop.sh
```

The desktop test creates a temporary profile and private D-Bus session. Run it from a graphical session or use `xvfb-run -a packaging/test-desktop.sh`. Set `WHATSAPP_CHECK_LOGIN=1` for the optional online QR screen check.

MIT licensed. This project is independent of WhatsApp and Meta.
