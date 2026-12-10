#!/usr/bin/env python3
"""Does the engine keep real time with several players? Counts ticks per second."""
import os
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.pop("MANSION_MP_FAST", None)
from engine_probe import Engine  # noqa: E402

n = int(sys.argv[1]) if len(sys.argv) > 1 else 4
e = Engine()
while True:
    t, v = e.read()
    if t == "E" and "ready" in v:
        break
for p in range(n):
    e.send(struct.pack("<cBB", b"J", p, p % 7 + 1))
t0 = time.time()
while time.time() - t0 < 2:
    e.read()
start = dict(count=e.count, t=time.time())
while time.time() - start["t"] < 8:
    e.read()
dt = time.time() - start["t"]
ticks = (e.count - start["count"]) / n
print("%d players: %.1f ticks per second over %.1fs" % (n, ticks / dt, dt))
e.p.kill()
