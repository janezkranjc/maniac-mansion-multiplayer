#!/usr/bin/env python3
"""Helpers for scripted play against the multiplayer engine.

A test script creates a World, joins kids and then issues sentences,
teleports, clicks and waits, checking the world's state along the way.
Needs MANSION_MP_DEBUG (set here) and normally MANSION_MP_FAST.
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("MANSION_MP_FAST", "1")
os.environ["MANSION_MP_DEBUG"] = "1"

from engine_probe import Engine, png, ROOT  # noqa: E402

VERBS = {"open": 1, "close": 2, "give": 3, "turn_on": 4, "turn_off": 5, "fix": 6, "unlock": 8,
         "push": 9, "pull": 10, "use": 11, "read": 12, "walk_to": 13, "pick_up": 14, "what_is": 15}


class Failed(Exception):
    pass


class World:
    def __init__(self, outdir="probe"):
        self.e = Engine()
        self.outdir = os.path.join(ROOT, outdir)
        os.makedirs(self.outdir, exist_ok=True)
        self.events = []
        self.players = {}   # kid -> player
        self.log = []
        while True:
            t, v = self.e.read()
            if t == "E" and "ready" in v:
                break

    # -- plumbing ----------------------------------------------------------

    def pump(self):
        t, v = self.e.read()
        if t == "E":
            ev = json.loads(v)
            self.events.append(ev)
            return ev
        return None

    def wait(self, frames):
        target = self.e.count + frames
        while self.e.count < target:
            self.pump()

    def _query(self, player, kind, ident, name):
        self.e.send(struct.pack("<cBBH", b"Q", player, kind, ident))
        for _ in range(100000):
            ev = self.pump()
            if ev and ev.get("ev") == name:
                return ev
        raise Failed("no answer to query")

    def state(self, kid):
        return self._query(self.players[kid], 0, 0, "state")

    def var(self, n):
        return self._query(0, 1, n, "var")["value"]

    def obj(self, n):
        return self._query(0, 2, n, "obj")

    def actor(self, n):
        return self._query(0, 3, n, "actor")

    def running(self, n):
        return bool(self._query(0, 4, n, "script")["running"])

    def st08(self, n):
        return bool(self.obj(n)["state"] & 8)

    def press(self, kid, cells, camera, frames=25):
        """Click keypad keys given as room cells (8 pixel units)."""
        for cx, cy in cells:
            self.until("keypad ready", lambda: self.var(68) == 255, limit=2000, step=5)
            self.click(kid, (cx - camera + 20) * 8 + 8, cy * 8 + 16 + 4, frames)

    def inv(self, kid):
        return self.state(kid)["inv"]

    # -- actions -----------------------------------------------------------

    def join(self, kid):
        player = len(self.players)
        self.players[kid] = player
        self.e.send(struct.pack("<cBB", b"J", player, kid))
        self.wait(20)
        return player

    def tp(self, kid, room, x, y, settle=30):
        self.e.send(struct.pack("<cBBBB", b"X", self.players[kid], room, x, y))
        self.wait(settle)

    def do(self, kid, verb, a, b=0, frames=120):
        """Run a sentence and give it time to play out."""
        v = VERBS[verb] if isinstance(verb, str) else verb
        self.e.send(struct.pack("<cBBHH", b"S", self.players[kid], v, a, b))
        self.wait(frames)
        self.idle(kid)

    def start(self, kid, verb, a, b=0):
        """Queue a sentence without waiting for it to finish."""
        v = VERBS[verb] if isinstance(verb, str) else verb
        self.e.send(struct.pack("<cBBHH", b"S", self.players[kid], v, a, b))

    def idle(self, kid, limit=6000):
        """Wait until the kid can be controlled again (no cutscene, not walking)."""
        for _ in range(limit // 10):
            s = self.state(kid)
            if not s["cutscene"] and s["director"] < 0 and not s["moving"] and s["userput"] > 0 and not s["sentences"]:
                return s
            self.wait(10)
        raise Failed("kid %d never became idle: %s" % (kid, s))

    def click(self, kid, x, y, frames=20):
        self.e.send(struct.pack("<cBhhB", b"M", self.players[kid], x, y, 1))
        self.wait(frames)

    def key(self, kid, code, frames=10):
        self.e.send(struct.pack("<cBB", b"K", self.players[kid], code))
        self.wait(frames)

    def until(self, what, test, limit=20000, step=20):
        for _ in range(limit // step):
            if test():
                return
            self.wait(step)
        raise Failed("timed out waiting for: " + what)

    def shot(self, kid, name):
        p = self.players[kid]
        if p in self.e.frames:
            png(os.path.join(self.outdir, name + ".png"), 320, 200, self.e.frames[p], self.e.pal)

    # -- checks ------------------------------------------------------------

    def check(self, what, ok):
        self.log.append((what, bool(ok)))
        print(("ok    " if ok else "FAIL  ") + what, flush=True)
        if not ok:
            raise Failed(what)

    def has(self, kid, obj, what=None):
        self.check(what or "kid %d holds object %d" % (kid, obj), obj in self.inv(kid))

    def step(self, what, kid, verb, a, b=0, test=None, frames=150, tries=3):
        """A sentence that must have an effect. A cutscene that starts
        elsewhere cancels pending sentences (as in the original game, where
        the player would click again), so try a few times."""
        ok = False
        for attempt in range(tries):
            self.idle(kid)
            self.do(kid, verb, a, b, frames=frames)
            for _ in range(10):
                ok = test()
                if ok:
                    break
                self.wait(20)
            if ok:
                break
            print('      (again: %s)' % what, flush=True)
        self.check(what, ok)

    def close(self):
        self.e.p.kill()
