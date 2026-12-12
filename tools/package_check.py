#!/usr/bin/env python3
"""The package of left things is picked up the way things in the game are:
choose "Pick up" (or "Open"), click the package, click it again."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_MP_FAST"] = "1"
os.environ["MANSION_MP_DEBUG"] = "1"
from engine_probe import Engine, png, ROOT  # noqa: E402

KEY = 55
PACKAGE = 12          # the owner number of things in the package
PICK_UP = (140, 163)  # the verbs, on the screen
OPEN = (70, 155)
SENTENCE_LINE = (100, 148)


def check(what, ok):
    global failed
    failed += not ok
    print(("ok    " if ok else "FAIL  ") + what, flush=True)


failed = 0


class Run:
    def __init__(self):
        self.e = Engine()
        while not self.e.ready:
            self.e.read()

    def wait(self, n):
        target = self.e.count + n
        while self.e.count < target:
            self.e.read()

    def query(self, player, kind=0, ident=0, name="state"):
        self.e.send(struct.pack("<cBBH", b"Q", player, kind, ident))
        while True:
            t, v = self.e.read()
            if t == "E":
                ev = json.loads(v)
                if ev.get("ev") == name:
                    return ev

    def click(self, player, at, frames=30):
        self.e.send(struct.pack("<cBhhB", b"M", player, at[0], at[1], 1))
        self.wait(frames)

    def shot(self, player, name):
        png(os.path.join(ROOT, "probe", name + ".png"), 320, 200, self.e.frames[player], self.e.pal)

    def setup(self):
        """Dave takes the front door key and leaves; Bernard stands outside."""
        e = self.e
        e.send(struct.pack("<cBB", b"J", 0, 3))
        self.wait(20)
        e.send(struct.pack("<cBB", b"J", 1, 5))
        self.wait(40)
        e.send(struct.pack("<cBBBB", b"X", 0, 1, 45, 60))
        self.wait(30)
        for verb, obj in ((10, 54), (14, KEY)):
            e.send(struct.pack("<cBBHH", b"S", 0, verb, obj, 0))
            self.wait(200)
        e.send(struct.pack("<cB", b"L", 0))
        self.wait(40)
        return self.query(1, 2, KEY, "obj")["owner"] == PACKAGE

    def has_key(self):
        return KEY in self.query(1)["inv"]


PACKAGE_AT = (120, 130)


def moved(r, before):
    now = r.query(1)
    return now["x"] != before["x"] or now["moving"] == 1


# One click names it, as with anything else in the game; nothing happens yet.
r = Run()
check("the key of somebody who left is in the package", r.setup())
start = r.query(1)
r.click(1, PACKAGE_AT)
r.shot(1, "package_walk_to")
check("one click on the package does not move the kid", not moved(r, start))
r.click(1, PACKAGE_AT, 200)
check("a second click walks the kid to it", r.query(1)["x"] != start["x"])
check("walking to it does not take what is in it", not r.has_key())

# Pick up, package, package.
r.e.send(struct.pack("<cBBBB", b"X", 1, 44, start["x"], start["y"]))
r.wait(30)
start = r.query(1)
r.click(1, PICK_UP)
r.click(1, PACKAGE_AT)
r.shot(1, "package_pick_up")
check("after Pick up and one click the kid still stands", not moved(r, start) and not r.has_key())
r.click(1, PACKAGE_AT, 250)
check("the second click picks it up", r.has_key())
r.shot(1, "package_taken")
r.e.p.kill()

# The second click can be on the sentence line instead.
r = Run()
r.setup()
r.click(1, PICK_UP)
r.click(1, PACKAGE_AT)
r.click(1, SENTENCE_LINE, 250)
check("a click on the sentence line carries it out too", r.has_key())
r.e.p.kill()

# Opening it does the same.
r = Run()
r.setup()
r.click(1, OPEN)
r.click(1, PACKAGE_AT)
r.shot(1, "package_open")
r.click(1, PACKAGE_AT, 250)
check("opening it takes what is in it too", r.has_key())
r.e.p.kill()

# Clicking something else in between drops the package from the sentence.
r = Run()
r.setup()
start = r.query(1)
r.click(1, PICK_UP)
r.click(1, PACKAGE_AT)
r.click(1, PICK_UP)
r.click(1, PACKAGE_AT, 250)
check("choosing a verb again starts the sentence over", not r.has_key() and not moved(r, start))
r.e.p.kill()

print("FAILED" if failed else "all good")
sys.exit(1 if failed else 0)
