#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target" DEBIAN_FRONTEND=noninteractive
case "$(dpkg --print-architecture)" in
  amd64) label=x64 ;;
  arm64) label=arm64 ;;
  *) exit 2 ;;
esac
case "$1" in
  native) ;;
  release)
    test "$label" = x64
    for manifest in Cargo.toml desktop/Cargo.toml; do
      version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$manifest" | head -1)
      test -n "$version" && test "$CNB_BRANCH" = "v$version" || {
        echo "Expected tag v$version for $manifest" >&2
        exit 1
      }
    done
    dpkg --add-architecture arm64 ;;
  *) exit 2 ;;
esac
apt-get update
apt-get install -y --no-install-recommends python3 pkg-config binutils libasound2-dev libudev-dev libxkbcommon-dev
package() {
  python3 scripts/package.py "linux-$1" "$2"
  sh packaging/deb.sh "linux-$1"
  test "$(dpkg-deb -f "dist/YaesuServer-Linux-$1.deb" Architecture)" = "$3"
}
cargo test --release --locked
cargo build --release --locked
cargo build --release --locked --manifest-path desktop/Cargo.toml
python3 tests/headless.py target/release/YaesuServer
YAESU_BIN=target/release timeout 180 python3 tests/loopback.py
package "$label" target/release "$(dpkg --print-architecture)"
dpkg-deb -x "dist/YaesuServer-Linux-$label.deb" target/deb
python3 tests/installed.py target/deb/usr/bin
if [[ $1 == release ]]; then
  apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu g++-aarch64-linux-gnu libasound2-dev:arm64 libudev-dev:arm64 libxkbcommon-dev:arm64
  rustup target add aarch64-unknown-linux-gnu
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
  export PKG_CONFIG_LIBDIR_aarch64_unknown_linux_gnu=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig
  export PKG_CONFIG_ALLOW_CROSS_aarch64_unknown_linux_gnu=1
  for manifest in Cargo.toml desktop/Cargo.toml; do
    cargo build --release --locked --target aarch64-unknown-linux-gnu --manifest-path "$manifest"
  done
  package arm64 target/aarch64-unknown-linux-gnu/release arm64
  cd dist
  sha256sum YaesuServer-Linux-{x64,arm64}.{tar.gz,deb} > SHA256SUMS.txt
fi
