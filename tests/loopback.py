"""Run the packaged executable with no radio or audio devices."""
import os
import socket
import time
import struct
import subprocess
import tempfile
import shutil
from pathlib import Path

exe = Path(__file__).resolve().parents[1] / os.environ.get("YAESU_BIN", "bin") / ("RadioService.exe" if os.name == "nt" else "RadioService")
sockets = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(4)]
for i, sock in enumerate(sockets):
    sock.connect(("127.0.0.1", 50000 + i))
    sock.settimeout(1)

def send(ch, dev, mid, body, sockets=sockets):
    data = struct.pack("<HHH", dev, mid, len(body)) + body
    hdr = struct.pack("<HHHBB", 0x5a5a, len(data)+4, 256, 1, 2)
    sockets[ch].send(hdr + bytes(v ^ 3 ^ (-i & 255) for i,v in enumerate(data)))

def receive(ch, dev, mid, sockets=sockets):
    for _ in range(30):
        b = sockets[ch].recv(65536)
        assert struct.unpack("<HHH", b[:6]) == (0x5a5a, len(b)-4, 256)
        data = bytes(v ^ b[6] ^ b[7] ^ (-i & 255) for i,v in enumerate(b[8:]))
        d,m,n = struct.unpack("<HHH", data[:6])
        assert d == dev and n == len(data)-6
        if m == mid + 128:
            return data[6:]
        assert m == 0x185
    raise AssertionError("missing reply")

def test():
    login = struct.pack("<2x33s33s", b"demo", b"demo-radio")
    send(0,0,257,login)
    body = receive(0,0,257)
    sid = body[:4]
    assert len(body)==14 and any(sid) and not any(body[4:])
    send(0,0,261,sid+bytes(4)+b"putfile")
    assert receive(0,0,261)[8:].rstrip(b"\0")==b"Ready"
    send(0,0,261,sid+bytes([1,0,0,0,42]))
    assert receive(0,0,261)[8:].rstrip(b"\0")==b"Receive"
    for ch,dev in enumerate([0,1,2,6]):
        if ch:
            send(0,dev,259,sid+bytes(2)+(struct.pack("<I",115200) if ch==1 else b""))
            assert receive(0,dev,259)==bytes(4)
            send(ch,dev,260,sid)
            assert receive(ch,dev,260)==bytes(4)
        send(ch,dev,263,sid)
        assert receive(ch,dev,263)==bytes(1)
    for rate in (38400,19200,9600,4800):
        send(1,1,264,sid+struct.pack("<I",rate))
    for _ in range(2):
        send(1,1,261,sid+bytes(4)+b"FA;")
    assert receive(1,1,261)[4:]==b"FA014074000;"
    send(1,1,261,sid+bytes(4)+b"TX1;")
    assert receive(1,1,261)[4:]==b"TX1;"
    audio = struct.pack("<HBBI8xHHBBH",1,3,1,8000,2000,1000,100,100,80)+bytes([255])*80
    for _ in range(2):
        send(2,2,261,sid+audio)
    for _ in range(30):
        data = receive(2,2,261)
        if data[2]==3:
            break
    assert len(data)==104 and data==receive(2,2,261)
    assert len(receive(3,6,261))==4096
    send(0,6,262,sid)
    assert receive(0,6,262)==bytes(4)
    send(0,0,258,bytes(1)+sid+bytes(4))
    assert receive(0,0,258)==sid

def wait_ready(proc):
    for line in proc.stderr:
        if line.startswith(b"@idle"):
            return
    raise AssertionError("server exited before ready")


with tempfile.TemporaryDirectory() as folder:
    local=Path(folder)/exe.name
    shutil.copy2(exe,local)
    proc=subprocess.Popen([local,"demo","--debug"],cwd=folder,stderr=subprocess.PIPE)
    try:
        wait_ready(proc)
        assert proc.poll() is None
        for _ in range(3):
            send(0,0,257,struct.pack("<2x33s33s", b"demo", b"demo-radio"))
            sid = receive(0,0,257)[:4]
            assert any(sid)
            send(0,1,259,sid+struct.pack("<HI",50001,115200))
            assert receive(0,1,259)==bytes(4)
            send(1,1,260,sid)
            assert receive(1,1,260)==bytes(4)
            for seq,cmd in enumerate((b"PS1;",b"AI0;",b"AI;"),1):
                send(1,1,261,sid+struct.pack("<HH",seq,0)+cmd)
                reply = receive(1,1,261)
                assert reply[:2]==struct.pack("<H",seq)
                assert reply[4:]==(b"AI0;" if cmd==b"AI;" else cmd)
            send(0,0,258,bytes([1])+sid+bytes(4))
            assert receive(0,0,258)==sid
        print("PASS: three CAT negotiation and logout cycles")
        test()
        log = next(Path(folder,"logs").glob("*.log")).read_text(encoding="utf8")
        assert "session ended" in log and "audio profile" in log
        for rate in (115200,38400,19200,9600,4800):
            assert f"CAT probe={rate} fixed=38400" in log
        print("PASS: UDP Control CAT Audio Scope and debug log")
    finally:
        proc.terminate()
        proc.wait(timeout=3)
        for s in sockets:
            s.close()

class Client:
    def __init__(self, ip, user, password):
        self.socks = []
        self.seq = 0
        for port in ports:
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.connect((ip, port))
            sock.settimeout(2)
            self.socks.append(sock)
        body = self.request(0, 0, 257, struct.pack("<2x33s33s", user, password))
        assert len(body) == 14 and not any(body[4:])
        self.sid = body[:4]
        for ch, dev in enumerate([1, 2, 6], 1):
            assert self.request(ch, dev, 260, self.sid) == bytes(4)

    def request(self, ch, dev, mid, data):
        send(ch, dev, mid, data, self.socks)
        return receive(ch, dev, mid, self.socks)

    def cat(self, data):
        self.seq += 1
        send(1, 1, 261, self.sid + struct.pack("<I", self.seq) + data, self.socks)

    def expect(self, data):
        assert receive(1, 1, 261, self.socks)[4:] == data

    def logout(self):
        assert self.request(0, 0, 258, bytes(1) + self.sid + bytes(4)) == self.sid
        for sock in self.socks:
            sock.close()


ports = [49990, 49997, 50003, 50009]
with tempfile.TemporaryDirectory() as folder:
    local = Path(folder) / exe.name
    shutil.copy2(exe, local)
    proc = subprocess.Popen([local, "demo", "--managed", "--bind",
                             "127.0.0.1,127.0.0.2", *map(str, ports)],
                            cwd=folder, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        wait_ready(proc)
        a = Client("127.0.0.1", b"demo", b"demo-radio")
        b = Client("127.0.0.2", b"test", b"test-radio")
        assert a.sid != b.sid
        for client in (a, b):
            assert len(receive(2, 2, 261, client.socks)) > 24
            assert len(receive(3, 6, 261, client.socks)) == 4096
        a.cat(b"FA007100000;")
        for client in (a, b):
            client.expect(b"FA007100000;")
        # A delayed copy of an earlier tuning command must not roll back the dial.
        a.cat(b"FA014074000;")
        for client in (a,b):
            client.expect(b"FA014074000;")
        send(1,1,261,a.sid+struct.pack("<I",1)+b"FA007100000;",a.socks)
        b.cat(b"FA;")
        for client in (a, b):
            client.expect(b"FA014074000;")
        a.cat(b"T")
        a.cat(b"X1;")
        for client in (a, b):
            client.expect(b"TX1;")
        for cmd in (b"TX1;", b"TX0;", b"TX;"):
            b.cat(cmd)
            b.expect(b"TX1;")
        a.expect(b"TX1;")
        a.logout()
        b.cat(b"TX;")
        b.expect(b"TX0;")
        for cmd in (b"TX1;", b"TX0;"):
            b.cat(cmd)
            b.expect(cmd)
        # Re-login on the same socket without a previous logout.
        b.cat(b"TX1;")
        b.expect(b"TX1;")
        old = b.sid
        body = b.request(0, 0, 257, struct.pack("<2x33s33s", b"test", b"test-radio"))
        b.sid = body[:4]
        assert b.sid != old and any(b.sid)
        assert b.request(1, 1, 260, b.sid) == bytes(4)
        b.cat(b"TX;")
        b.expect(b"TX0;")
        b.cat(b"TX1;")
        b.expect(b"TX1;")
        for seq in range(65):
            audio = struct.pack("<HBBI8xHHBBH", seq, 3, 1, 8000, 2000, 1000, 100, 100, 80)+bytes([255])*80
            send(2,2,261,b.sid+audio,b.socks)
            time.sleep(.01)
        b.cat(b"TX;")
        b.expect(b"TX1;")
        for _ in range(12):
            send(2,2,261,b.sid+audio,b.socks)
            time.sleep(.05)
        b.expect(b"TX0;")
        print("PASS: reconnect, sustained audio, duplicate-only TX watchdog")
        b.logout()
    finally:
        _, trace = proc.communicate(b"stop\n", timeout=5)
        print(trace.decode(errors="replace"))
    assert proc.returncode == 0 and not Path(folder, "logs").exists()
    assert trace.count(b"TX busy user=test") == 2
    assert trace.index(b"TX release user=demo") < trace.index(b"TX start user=test")
    print("PASS: two addresses, custom ports, shared CAT/audio/scope, exclusive TX and handoff")

with tempfile.TemporaryDirectory() as folder:
    local = Path(folder) / exe.name
    shutil.copy2(exe, local)
    proc = subprocess.Popen([local, "demo", "--managed", "--no-scope", "--bind",
                             "127.0.0.1", *map(str, ports)],
                            cwd=folder, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        wait_ready(proc)
        c = Client("127.0.0.1", b"demo", b"demo-radio")
        for _ in range(2):
            assert receive(3, 6, 261, c.socks) == bytes([255]) * 4096
            assert c.request(3, 6, 263, c.sid) == bytes(1)
        assert c.request(0, 6, 262, c.sid) == bytes(4)
        assert c.request(0, 6, 259, c.sid + bytes(2)) == bytes(4)
        assert c.request(3, 6, 260, c.sid) == bytes(4)
        assert c.request(3, 6, 263, c.sid) == bytes(1)
        c.logout()
    finally:
        proc.communicate(b"stop\n", timeout=5)
    assert proc.returncode == 0
    print("PASS: scope disabled, blank frames, ACK, close and reopen")


# Real service without USB audio. No client probes should be needed for liveness.
with tempfile.TemporaryDirectory() as folder:
    local = Path(folder) / exe.name
    shutil.copy2(exe, local)
    status = Path(folder, "service.status")
    Path(folder, "server.conf").write_text(
        "cat=-\nbaud=38400\ninput=-\noutput=-\nscope=off\nlogging=off\n")
    args = [local, "run", "--managed", "--user", "demo",
            "--password-stdin", "--ip", "127.0.0.1"]
    for channel, port in zip(("control", "cat", "audio", "scope"), ports):
        args.extend([f"--{channel}-port", str(port)])
    proc = subprocess.Popen(args, cwd=folder, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        proc.stdin.write(b"demo-radio\n")
        proc.stdin.flush()
        wait_ready(proc)
        c = Client("127.0.0.1", b"demo", b"demo-radio")
        assert status.read_text() == "@online 1"
        start = last = time.monotonic()
        for _ in range(8):
            assert receive(2, 2, 263, c.socks) == bytes(1)
            now = time.monotonic()
            assert now - last < 1
            last = now
        assert last - start > 1
        assert c.request(1, 1, 263, c.sid) == bytes(1)
        c.logout()
        for _ in range(100):
            if status.read_text() == "@idle":
                break
            time.sleep(.01)
        assert status.read_text() == "@idle"
    finally:
        proc.communicate(b"stop\n", timeout=5)
    assert proc.returncode == 0
    assert not status.exists()
    print("PASS: audio HEALTH without probes, CAT, logout and local IPC")
