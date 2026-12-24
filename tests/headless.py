"""Run on a native Linux release runner, without a display or session bus."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve()
dynamic = subprocess.check_output(["readelf", "-d", binary], text=True)
needed = re.findall(r"NEEDED.*?\[(.*?)\]", dynamic)
print("Direct dependencies:", needed)
blocked = ("libgtk", "libgdk", "libxdo.", "libX11", "libxcb", "libwayland",
           "libappindicator", "libayatana", "libdbus", "libxkbcommon")
assert needed and not any(name.startswith(blocked) for name in needed)

with tempfile.TemporaryDirectory() as folder:
    exe = Path(folder) / "YaesuServer"
    shutil.copy2(binary, exe)
    # Syntactically valid placeholder, never used to authenticate or start a service.
    config = Path(folder) / "server.conf"
    config.write_text("account=test,$argon2id$v=19$m=19456,t=2,p=1$YWJjZGVmZ2hpamtsbW5vcA$YWJjZGVmZ2hpamtsbW5vcGFicGNkZWZnaGlqa2xtbm8\n")
    env = {"HOME": folder, "LANG": "C", "PATH": os.defpath}
    for args in (["--cli"], []):
        result = subprocess.run([exe, *args], env=env, input=b"0\n",
                                stdout=subprocess.PIPE, check=True, timeout=10)
        assert b"Yaesu Server" in result.stdout and b"Save only" in result.stdout
        assert not (Path(folder) / "desktop.lock").exists()
