#!/bin/sh
set -eu
umask 022
case "$1" in
  linux-arm64) arch=arm64; label=arm64 ;;
  linux-x64) arch=amd64; label=x64 ;;
  *) exit 2 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1 | tr -d '\r')
dpkg --validate-version "$version"
base=dist/YaesuServer-Linux-$label
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
app=$root/usr/lib/yaesu-server
chmod 755 "$root"
mkdir -p "$app" "$root/usr/bin" "$root/usr/share/applications" "$root/DEBIAN"
tar -xzf "$base.tar.gz" --strip-components=1 -C "$app"
touch "$app/installed.flag"
for name in YaesuServer RadioService; do
    test -x "$app/$name"
    ln -s "../lib/yaesu-server/$name" "$root/usr/bin/$name"
done
install -Dm644 desktop/assets/yaesu.png "$root/usr/share/pixmaps/yaesu-server.png"
cat > "$root/usr/share/applications/yaesu-server.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Yaesu Server
Exec=/usr/bin/YaesuServer --tray
Icon=yaesu-server
Terminal=false
Categories=Network;HamRadio;
EOF
glibc=$(LC_ALL=C readelf -V "$app/YaesuServer" "$app/RadioService" "$app/libft4222.so" | grep -oE 'GLIBC_[0-9.]+' | sort -V | tail -1)
test -n "$glibc"
cat > "$root/DEBIAN/control" <<EOF
Package: yaesu-server
Version: $version
Architecture: $arch
Section: hamradio
Priority: optional
Maintainer: Yaesu Server maintainers <noreply@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= ${glibc#GLIBC_}), libasound2t64 | libasound2, libstdc++6, libgcc-s1
Recommends: libxkbcommon0
Description: Yaesu radio LAN server and configuration utility
 Includes the RadioService daemon, terminal wizard and desktop tray.
EOF
dpkg-deb --root-owner-group -Zxz -z5 --build "$root" "$base.deb"
dpkg-deb -I "$base.deb"
