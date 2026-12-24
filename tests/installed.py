"""Check that installed builds share a writable per-user configuration."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

folder = Path(sys.argv[1]).resolve()
suffix = ".exe" if os.name == "nt" else ""
service = folder / ("RadioService" + suffix)
assert service.resolve().with_name("installed.flag").is_file()
with tempfile.TemporaryDirectory() as temp:
    env = dict(os.environ, APPDATA=temp, XDG_CONFIG_HOME=temp, HOME=temp)
    config = Path(temp) / "yaesu-server/server.conf"
    config.parent.mkdir()
    config.write_text("account=test,$argon2id$v=19$m=19456,t=2,p=1$YWJjZGVmZ2hpamtsbW5vcA$YWJjZGVmZ2hpamtsbW5vcGFicGNkZWZnaGlqa2xtbm8\n")
    if os.name == "nt":
        with config.open("a") as stream:
            stream.write("ip=127.0.0.1\ncontrol_port=50000\ncat_port=50001\n"
                         "audio_port=50002\nscope_port=50003\ncat=-\nbaud=38400\n"
                         "input=-\noutput=-\nscope=off\nlogging=off\n")
    else:
        subprocess.run([folder / "YaesuServer", "--cli"], input=b"8\n", env=env,
                       check=True, timeout=15)
        assert "control_port=50000" in config.read_text()
    subprocess.run([service, "validate"], env=env, check=True, timeout=15)
