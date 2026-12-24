"""Build both debs from dist on Windows with Python 3.11+ and GNU binutils."""
import hashlib
import io
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile
import tomllib

from package import ROOT, TARGETS, check_binary

DIST = ROOT / "dist"


def add(tar, name, data=b"", mode=0o644, link=None):
    entry = tarfile.TarInfo("./" + name)
    entry.mode = mode
    entry.size = len(data)
    if link:
        entry.type = tarfile.SYMTYPE
        entry.linkname = link
    tar.addfile(entry, io.BytesIO(data))


def build(label, arch, work):
    stem = "YaesuServer-Linux-" + label
    machine = TARGETS["linux-" + label][1]
    binaries = {"YaesuServer", "RadioService", "libft4222.so"}
    app = "usr/lib/yaesu-server/"
    versions = []
    with tarfile.open(DIST / (stem + ".tar.gz")) as source, tarfile.open(
        work / "data.tar.xz", "w:xz", format=tarfile.GNU_FORMAT, preset=5
    ) as tar:
        for item in source:
            name = item.name.removeprefix(stem + "/")
            if not item.isfile() or not (name in binaries or re.fullmatch(r"locales/[\w-]+\.json", name)):
                raise ValueError(item.name)
            data = source.extractfile(item).read()
            if name in binaries:
                check_binary(data, machine, name)
                (work / name).write_bytes(data)
                info = subprocess.check_output(["readelf", "-V", name], cwd=work)
                versions.extend(re.findall(rb"GLIBC_([0-9.]+)", info))
                binaries.remove(name)
            add(tar, app + name, data, item.mode)
        if binaries:
            raise ValueError(f"Missing {binaries}")
        add(tar, app + "installed.flag")
        for name in ("YaesuServer", "RadioService"):
            add(tar, "usr/bin/" + name, mode=0o777, link="../lib/yaesu-server/" + name)
        add(tar, "usr/share/pixmaps/yaesu-server.png", (ROOT / "desktop/assets/yaesu.png").read_bytes())
        add(tar, "usr/share/applications/yaesu-server.desktop", b"""[Desktop Entry]
Type=Application
Name=Yaesu Server
Exec=/usr/bin/YaesuServer --tray
Icon=yaesu-server
Terminal=false
Categories=Network;HamRadio;
""")
        size = sum(max(1, (e.size + 1023) // 1024) for e in tar.getmembers())
    glibc = max(versions, key=lambda v: tuple(map(int, v.split(b".")))).decode()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf8"))["package"]["version"]
    control = f"""Package: yaesu-server
Version: {version}
Architecture: {arch}
Section: hamradio
Priority: optional
Maintainer: Yaesu Server maintainers <noreply@users.noreply.github.com>
Installed-Size: {size}
Depends: libc6 (>= {glibc}), libasound2t64 | libasound2, libstdc++6, libgcc-s1
Recommends: libxkbcommon0
Description: Yaesu radio LAN server and configuration utility
 Includes the RadioService daemon, terminal wizard and desktop tray.
"""
    with tarfile.open(work / "control.tar.xz", "w:xz", format=tarfile.GNU_FORMAT) as tar:
        add(tar, "control", control.encode())
    (work / "debian-binary").write_bytes(b"2.0\n")
    name = stem + ".deb"
    subprocess.run(["ar", "rcD", name, "debian-binary", "control.tar.xz", "data.tar.xz"],
                   cwd=work, check=True)
    (work / name).replace(DIST / name)
    print(name, arch, glibc)


if __name__ == "__main__":
    for label, arch in (("arm64", "arm64"), ("x64", "amd64")):
        with tempfile.TemporaryDirectory(dir=DIST) as folder:
            build(label, arch, Path(folder))
    (DIST / "SHA256SUMS.txt").write_bytes("".join(
        hashlib.sha256(p.read_bytes()).hexdigest() + "  " + p.name + "\n"
        for p in sorted(DIST.glob("YaesuServer-*"))
    ).encode())
