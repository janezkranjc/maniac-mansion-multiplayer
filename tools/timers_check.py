#!/usr/bin/env python3
"""A room's clock keeps its pace however many players are in the room, and
whoever comes and goes.

Runs the engine in lock-step so that ticks can be counted exactly.
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_MP_FAST"] = "1"
os.environ["MANSION_MP_DEBUG"] = "1"
os.environ["MANSION_STEP"] = "1"
from engine_probe import Engine  # noqa: E402

failed = 0

CLOCK_ROOM, PENDULUM = 10, (454, 455)


def check(what, ok):
    global failed
    failed += not ok
    print(("ok    " if ok else "FAIL  ") + what, flush=True)


class Run:
    def __init__(self):
        self.e = Engine()
        self.e.on_tick = lambda: None
        while not self.e.ready:
            self.e.read()

    def ticks(self, n):
        while n > 0:
            t, _ = self.e.read()
            n -= t == "T"

    def query(self, player, kind, ident, name):
        self.e.send(struct.pack("<cBBH", b"Q", player, kind, ident))
        while True:
            t, v = self.e.read()
            if t == "E":
                ev = json.loads(v)
                if ev.get("ev") == name:
                    return ev

    def join(self, player, kid):
        self.e.send(struct.pack("<cBB", b"J", player, kid))
        self.ticks(20)

    def put(self, player, room, x, y):
        self.e.send(struct.pack("<cBBBB", b"X", player, room, x, y))

    def leave(self, player):
        self.e.send(struct.pack("<cB", b"L", player))

    def close(self):
        self.e.p.kill()

    def pendulum(self):
        return tuple(self.query(0, 2, o, "obj")["state"] for o in PENDULUM)

    def swings(self, n, during=None):
        """Ticks at which the pendulum changed sides during the next n ticks."""
        at, last = [], self.pendulum()
        for i in range(n):
            if during:
                during(i)
            self.ticks(1)
            now = self.pendulum()
            if now != last:
                at.append(i)
                last = now
        return at


def gaps(at):
    return [b - a for a, b in zip(at, at[1:])]


def clock(players, during=None, n=900, outside=0):
    r = Run()
    for p in range(players + outside):
        r.join(p, 1 + p)
    for p in range(players):
        r.put(p, CLOCK_ROOM, 30 + 10 * p, 60)
    r.ticks(40)
    at = r.swings(n, (lambda i: during(r, i)) if during else None)
    r.close()
    return at


alone = clock(1)
print("      pendulum alone:", gaps(alone))
check("the clock swings when one player watches", len(alone) >= 4)
pace = gaps(alone)[1]

pair = clock(2)
print("      pendulum with two:", gaps(pair))
check("with two players in the room it swings at the same pace", gaps(pair)[1:] == gaps(alone)[1:len(pair) - 1])


def third_arrives(r, i):
    if i == 200:
        r.put(2, CLOCK_ROOM, 50, 60)


arrive = clock(2, third_arrives, outside=1)
print("      pendulum, a third player walks in:", gaps(arrive))
check("somebody walking in does not disturb it", all(g == pace for g in gaps(arrive)[1:]))


def one_goes(r, i):
    if i == 200:
        r.put(1, 44, 100, 60)


goes = clock(2, one_goes)
print("      pendulum, one of two walks out:", gaps(goes))
check("somebody walking out does not stop it", len(goes) >= len(alone) - 1 and all(g == pace for g in gaps(goes)[1:]))


def first_goes(r, i):
    if i == 200:
        r.put(0, 44, 100, 60)


goes = clock(2, first_goes)
print("      pendulum, the one who came first walks out:", gaps(goes))
check("nor when it is the one who came in first", len(goes) >= len(alone) - 1 and all(g == pace for g in gaps(goes)[1:]))


def first_quits(r, i):
    if i == 200:
        r.leave(0)


quits = clock(2, first_quits)
print("      pendulum, the one who came first leaves the game:", gaps(quits))
check("nor when that one leaves the game", len(quits) >= len(alone) - 1 and all(g == pace for g in gaps(quits)[1:]))


def all_go(r, i):
    if i == 200:
        r.put(0, 44, 100, 60)
    if i == 300:
        r.put(1, 44, 110, 60)
    if i == 600:
        r.put(1, CLOCK_ROOM, 30, 60)


empty = clock(2, all_go)
print("      pendulum, both walk out and one comes back:", gaps(empty))
check("the clock stops when the last one walks out and starts again later",
      any(g > 250 for g in gaps(empty)) and not any(300 < a < 590 for a in empty) and empty[-1] > 800)


def one_quits(r, i):
    if i == 200:
        r.leave(1)


quits = clock(2, one_quits)
print("      pendulum, one of two leaves the game:", gaps(quits))
check("somebody leaving the game does not stop it", len(quits) >= len(alone) - 1 and all(g == pace for g in gaps(quits)[1:]))


print("FAILED" if failed else "all good")
sys.exit(1 if failed else 0)
