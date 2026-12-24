#!/usr/bin/env bash
# Run inside the CNB amd64 Rust container.
set -euo pipefail
cd "$(dirname "$0")/.."
export DEBIAN_FRONTEND=noninteractive CARGO_TARGET_DIR="$PWD/target"
dpkg --add-architecture i386
apt-get update
apt-get install -y --no-install-recommends curl ca-certificates python3 clang llvm lld \
  wine wine64 wine32:i386 xvfb xauth fonts-wine fonts-dejavu-core cabextract
target=x86_64-pc-windows-msvc
rustup target add "$target"
cargo install cargo-xwin --locked --version '=0.25.0'
export XWIN_HTTP_RETRIES=5
mkdir -p target/install
(
  cd desktop/assets
  llvm-rc /fo ../../target/icon.res icon.rc
  llvm-cvtres /machine:x64 /out:../../target/icon.obj ../../target/icon.res
)
cargo xwin build --release --locked --target "$target"
YAESU_ICON_OBJ="$PWD/target/icon.obj" cargo xwin build --release --locked \
  --target "$target" --manifest-path desktop/Cargo.toml
python3 scripts/package.py windows-x64 "target/$target/release"
python3 scripts/cnb-installer.py

# Pin both the upstream release and its WinGet SHA-256.
inno=target/install/innosetup-6.5.4.exe
curl --fail --location --retry 4 --output "$inno" \
  https://github.com/jrsoftware/issrc/releases/download/is-6_5_4/innosetup-6.5.4.exe
echo "fa73bf47a4da250d185d07561c2bfda387e5e20db77e4570004cf6a133cc10b1  $inno" | sha256sum -c -
export WINEPREFIX="$PWD/target/cnb-wine" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
export APP_VERSION
APP_VERSION=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
timeout 600 xvfb-run -a bash -eu <<'WINE'
wineboot --init
wine target/install/innosetup-6.5.4.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER '/DIR=C:\Inno'
wine 'C:\Inno\ISCC.exe' "/DAppVersion=$APP_VERSION" \
  "/DPayload=$(winepath -w "$PWD/target/cnb-payload")" "$(winepath -w "$PWD/packaging/windows.iss")"
wineserver -w
WINE
test -s dist/YaesuServer-Windows-x64-Setup.exe
