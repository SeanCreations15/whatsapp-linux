pkgname=whatsapp-linux-rust
pkgver=1.0.0_beta.1
pkgrel=1
pkgdesc="Unofficial WhatsApp Web client using GTK4 and WebKitGTK"
arch=('x86_64')
url="https://github.com/SeanCreations15/whatsapp-linux"
license=('MIT')
depends=('gtk4' 'webkitgtk-6.0' 'gst-plugins-good' 'gst-plugins-bad' 'gst-libav')
makedepends=('cargo' 'git')
optdepends=('hunspell-en_gb: UK English spelling' 'pipewire: screen sharing')
source=("git+$url.git#branch=rust-rewrite")
sha256sums=('SKIP')
build() {
  cd whatsapp-linux
  cargo build --locked --release
}
package() {
  cd whatsapp-linux
  local id=io.github.SeanCreations15.WhatsAppLinux
  install -Dm755 target/release/whatsapp-linux "$pkgdir/usr/bin/$pkgname"
  install -Dm644 assets/icon.png "$pkgdir/usr/share/icons/hicolor/512x512/apps/$id.png"
  install -Dm644 packaging/$id.desktop "$pkgdir/usr/share/applications/$id.desktop"
  sed -i "s/^Exec=whatsapp-linux/Exec=$pkgname/" "$pkgdir/usr/share/applications/$id.desktop"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
