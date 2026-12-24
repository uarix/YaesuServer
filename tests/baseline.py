"""Windows Release loopback baseline. Requires psutil. Never opens radio hardware."""
import ctypes
from ctypes import wintypes
import os
import shutil
import socket
import statistics
import struct
import subprocess
import tempfile
import time
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / os.environ.get("YAESU_BIN", "target/release") / "RadioService.exe"
PORTS = (49990, 49997, 50003, 50009)
DURATION = 12


def cycles(handle):
    value = ctypes.c_ulonglong()
    if not ctypes.windll.kernel32.QueryProcessCycleTime(wintypes.HANDLE(handle), ctypes.byref(value)):
        raise ctypes.WinError()
    return value.value


def request(sock, device, mid, body):
    data = struct.pack("<HHH", device, mid, len(body)) + body
    sock.send(struct.pack("<HHHBB", 0x5a5a, len(data)+4, 256, 1, 2)
              + bytes(v ^ 3 ^ (-i & 255) for i, v in enumerate(data)))
    reply = sock.recv(65536)
    raw = bytes(v ^ reply[6] ^ reply[7] ^ (-i & 255) for i, v in enumerate(reply[8:]))
    assert struct.unpack("<HHH", raw[:6]) == (device, mid+128, len(raw)-6)
    return raw[6:]


def connect():
    sockets = []
    for port in PORTS:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("127.0.0.1", port))
        s.settimeout(2)
        sockets.append(s)
    answer = request(sockets[0], 0, 257, struct.pack("<2x33s33s", b"demo", b"demo-radio"))
    assert any(answer[:4]) and not any(answer[4:])
    for i, device in enumerate((1, 2, 6), 1):
        assert request(sockets[i], device, 260, answer[:4]) == bytes(4)
    for s in sockets[2:]:
        s.setblocking(False)
    return sockets, answer[:4]


def sample(proc, clients, handle, demo=False):
    times = []
    rss, private = [], []
    packets = [0, 0]
    start = time.perf_counter()
    switches = proc.num_ctx_switches().voluntary
    initial = cycles(handle)
    prev = proc.cpu_times()
    while time.perf_counter() - start < DURATION:
        for socks, sid in clients:
            before = time.perf_counter()
            assert request(socks[1], 1, 263, sid) == bytes(1)
            times.append((time.perf_counter() - before) * 1000)
            for i, s in enumerate(socks[2:]):
                try:
                    while s.recv(65536):
                        packets[i] += 1
                except BlockingIOError:
                    pass
        mem = proc.memory_info()
        rss.append(mem.rss)
        private.append(mem.private)
        time.sleep(.05)
    end = proc.cpu_times()
    delta = cycles(handle) - initial
    count = proc.num_ctx_switches().voluntary - switches
    elapsed = time.perf_counter() - start
    cpu = 100 * (end.user + end.system - prev.user - prev.system) / elapsed
    mib = 1024 ** 2
    print(f"clients={len(clients)} CPU={cpu:.2f}% of one core RSS={statistics.median(rss)/mib:.2f}MiB "
          f"private={statistics.median(private)/mib:.2f}MiB peakRSS={mem.peak_wset/mib:.2f}MiB "
          f"MschedCycles/s={delta/elapsed/1e6:.2f} switches/s={count/elapsed:.1f} "
          f"audio/s={packets[0]/elapsed:.1f} scope/s={packets[1]/elapsed:.1f}",
          f"CAT HEALTH p95={statistics.quantiles(times,n=100)[94]:.2f}ms" if times else "", flush=True)


    if clients and demo:
        assert packets[0] / elapsed > 190 * len(clients), "audio cadence fell below 95%"
        assert packets[1] / elapsed > 45 * len(clients), "scope cadence fell below 90%"


def run(demo):
    with tempfile.TemporaryDirectory() as folder:
        local = Path(folder) / BIN.name
        shutil.copy2(BIN, local)
        args = [local, "demo", "--managed", "--bind", "127.0.0.1", *map(str, PORTS)] if demo else [
            local, "run", "--no-config", "--managed", "--ip", "127.0.0.1", "--user", "demo", "--password-stdin"]
        if not demo:
            for ch, port in zip(("control", "cat", "audio", "scope"), PORTS):
                args.extend([f"--{ch}-port", str(port)])
        child = subprocess.Popen(args, cwd=folder, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
        clients = []
        try:
            if not demo:
                child.stdin.write(b"demo-radio\n")
                child.stdin.flush()
            for line in child.stderr:
                if line.startswith(b"@idle"):
                    break
            else:
                raise RuntimeError("service not ready")
            p = psutil.Process(child.pid)
            print("demo" if demo else "run, devices disabled", flush=True)
            for n in ([1, 4] if demo else [0, 1]):
                while len(clients) < n:
                    clients.append(connect())
                sample(p, clients, child._handle, demo)
        finally:
            for socks, _ in clients:
                for s in socks:
                    s.close()
            child.communicate(b"stop\n", timeout=5)


if __name__ == "__main__":
    run(False)
    run(True)
