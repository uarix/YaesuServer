"""Package a native release using only tracked inputs and the two Cargo binaries."""
import argparse
import hashlib
import io
from pathlib import Path
import struct
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DRIVERS = ROOT / "drivers"
TARGETS = {
    "windows-x64": ("Windows-x64", 0x8664, ["ftd2XX.dll", "LibFT4222-64.dll"]),
    "linux-x64": ("Linux-x64", 62, ["libft4222.so"]),
    "linux-arm64": ("Linux-arm64", 183, ["libft4222.so"]),
}


def check_binary(data, machine, name):
    if machine == 0x8664:
        offset = struct.unpack_from("<I", data, 60)[0]
        valid = (data[:2] == b"MZ" and data[offset:offset+4] == b"PE\0\0"
                 and struct.unpack_from("<H", data, offset+4)[0] == machine)
    else:
        valid = (data[:6] == b"\x7fELF\x02\x01"
                 and struct.unpack_from("<H", data, 18)[0] == machine)
    if not valid:
        raise ValueError(f"Unexpected binary format or architecture: {name}")


def package(platform, binaries, dest):
    label, machine, libraries = TARGETS[platform]
    windows = platform == "windows-x64"
    stem = "YaesuServer-" + label
    programs = [n + (".exe" if windows else "") for n in ("YaesuServer", "RadioService")]
    files = {name: (binaries / name).read_bytes() for name in programs}
    hashes = {}
    for line in (DRIVERS / "SHA256SUMS.txt").read_text().splitlines():
        digest, path = line.split()
        hashes[path] = digest
    for name in libraries:
        path = f"{platform}/{name}"
        data = (DRIVERS / path).read_bytes()
        if hashlib.sha256(data).hexdigest() != hashes[path]:
            raise ValueError(f"Driver checksum mismatch: {path}")
        files[name] = data
    for name, data in files.items():
        check_binary(data, machine, name)
    for path in sorted((ROOT / "locales").glob("*.json")):
        files["locales/" + path.name] = path.read_bytes()
    dest.mkdir(parents=True, exist_ok=True)
    archive = dest / (stem + (".zip" if windows else ".tar.gz"))
    if windows:
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in files.items():
                z.writestr(name, data)
        with zipfile.ZipFile(archive) as z:
            contents = {name: z.read(name) for name in z.namelist()}
    else:
        with tarfile.open(archive, "w:gz") as tar:
            for name, data in files.items():
                entry = tarfile.TarInfo(f"{stem}/{name}")
                entry.mode = 0o755 if name in programs else 0o644
                entry.size = len(data)
                tar.addfile(entry, io.BytesIO(data))
        with tarfile.open(archive) as tar:
            contents = {}
            for entry in tar:
                name = entry.name.removeprefix(stem + "/")
                if name in programs and entry.mode != 0o755:
                    raise ValueError(f"Missing executable mode: {name}")
                contents[name] = tar.extractfile(entry).read()
    if contents != files:
        raise ValueError(f"Archive verification failed: {archive}")
    print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=TARGETS)
    parser.add_argument("binaries", type=Path)
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    package(args.platform, args.binaries, args.out)
