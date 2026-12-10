#!/usr/bin/env python3
"""Find where on screen the doorbell is, by clicking: Push, then a spot."""
import os, struct, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_MP_FAST"] = "1"
from engine_probe import Engine
e = Engine()
def wait(n):
    t = e.count + n
    while e.count < t:
        e.read()
def click(x, y, n=10):
    e.send(struct.pack("<cBhhB", b"M", 0, x, y, 1)); wait(n)
while True:
    t, v = e.read()
    if t == "E" and "ready" in v: break
e.send(struct.pack("<cBB", b"J", 0, 3)); wait(30)
click(2, 125, 250)
for _ in range(3): click(5, 130, 220)
for y in range(28, 76, 6):
    for x in list(range(150, 180, 6)) + list(range(262, 300, 6)):
        before = len(e.audio)
        click(20, 156, 6)
        click(x, y, 8)
        click(x, y, 160)
        if len(e.audio) > before + 2:
            print("sound after Push at", x, y, flush=True)
            wait(500)
e.p.kill()
