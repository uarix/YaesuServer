"""Prepare the same Inno Setup payload as packaging/windows.ps1 on Linux."""
import hashlib
from pathlib import Path
import shutil
import zipfile

root = Path(__file__).resolve().parents[1]
drivers = root / "drivers"
archive = "windows-x64/CDM-v2.12.36.20-WHQL-Certified.zip"
checks = {name: digest for digest, name in (
    line.split() for line in (drivers / "SHA256SUMS.txt").read_text().splitlines()
)}
cdm = drivers / archive
if hashlib.sha256(cdm.read_bytes()).hexdigest() != checks[archive]:
    raise SystemExit("Unexpected FTDI CDM archive")
driver_dir = root / "target/install/cdm-desktop"
payload = root / "target/cnb-payload"
for folder, source in ((driver_dir, cdm), (payload, root / "dist/YaesuServer-Windows-x64.zip")):
    if folder.exists():
        shutil.rmtree(folder)
    with zipfile.ZipFile(source) as z:
        z.extractall(folder)
runtime = next(p for p in driver_dir.rglob("*")
               if p.relative_to(driver_dir).as_posix().lower() == "amd64/ftd2xx64.dll")
if runtime.read_bytes() != (payload / "ftd2XX.dll").read_bytes():
    raise SystemExit("CDM runtime differs from packaged D2XX DLL")
(payload / "installed.flag").touch()
