#!/usr/bin/env bash
# Run inside the CNB amd64 Rust container.
set -euo pipefail
cd "$(dirname "$0")/.."
export DEBIAN_FRONTEND=noninteractive CARGO_TARGET_DIR="$PWD/target"
dpkg --add-architecture i386
apt-get update
apt-get install -y --no-install-recommends gnupg gpgv
# Debian bookworm ships Wine 8, whose shell32.SHGetKnownFolderPath fails with
# E_INVALIDARG when Inno Setup 6.5.4 expands "autopf"; use WineHQ stable 11.
install -d /etc/apt/keyrings
curl --fail --location --retry 4 https://dl.winehq.org/wine-builds/winehq.key \
  | gpg --dearmor > /etc/apt/keyrings/winehq-archive.key
echo "deb [arch=amd64,i386 signed-by=/etc/apt/keyrings/winehq-archive.key] \
  https://mirrors.tuna.tsinghua.edu.cn/wine-builds/debian bookworm main" \
  > /etc/apt/sources.list.d/winehq-bookworm.list
# Do not limit apt-get update with Dir::Etc::sourcelist: that hides Debian's
# indexes and makes clang, xvfb, etc. unavailable on the next install.
apt-get update
apt-get install -y --no-install-recommends curl ca-certificates python3 clang llvm lld \
  winehq-stable xvfb xauth x11-utils fonts-wine fonts-dejavu-core cabextract
wine --version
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
run_wine() {
  # Start a dedicated Xvfb for Wine instead of relying on xvfb-run with an
  # inherited DISPLAY/XAUTHORITY from the build environment.
  local n=99 display auth="$PWD/target/.Xauthority" pid
  while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
  display=":$n"
  rm -f "$auth"
  Xvfb "$display" -screen 0 1280x1024x24 -nolisten tcp >"$PWD/target/xvfb.log" 2>&1 &
  pid=$!
  # EXIT traps run in global scope where function-local variables are gone;
  # bake their values into the trap command so set -u cannot trip on them.
  trap "kill \"$pid\" 2>/dev/null || true; wait \"$pid\" 2>/dev/null || true; rm -f \"$auth\"" EXIT
  for _ in $(seq 1 50); do
    DISPLAY="$display" XAUTHORITY="$auth" xdpyinfo >/dev/null 2>&1 && break
    sleep 0.1
  done
  DISPLAY="$display" XAUTHORITY="$auth" xdpyinfo >/dev/null 2>&1 || {
    cat "$PWD/target/xvfb.log" >&2
    return 1
  }
  DISPLAY="$display" XAUTHORITY="$auth" timeout 600 bash -eu "$@"
}
run_wine -c '
wineboot --init
wine target/install/innosetup-6.5.4.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER "/DIR=C:\Inno"
wine "C:\Inno\ISCC.exe" "/DAppVersion=$APP_VERSION" \
  "/DPayload=$(winepath -w "$PWD/target/cnb-payload")" "$(winepath -w "$PWD/packaging/windows.iss")"
wineserver -w
'
test -s dist/YaesuServer-Windows-x64-Setup.exe
