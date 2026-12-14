#!/usr/bin/env python3
"""Edna mode: one player is Nurse Edna. She starts by the fridge in the
kitchen, has every verb but Pick up, which is Capture, and Capture on a
kid plays the game's own scene of her taking the kid to the dungeon, after
which she is back in her room. While she is a player the game does not
move her on its own."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_MP_FAST"] = "1"
os.environ["MANSION_MP_DEBUG"] = "1"
os.environ["MANSION_MP_EDNA"] = "1"
from engine_probe import Engine, png, ROOT  # noqa: E402

EDNA, DAVE, SYD = 10, 3, 1
KITCHEN, DUNGEON, EDNAS_ROOM, OUTSIDE = 7, 4, 19, 44
CAPTURE = (125, 163)      # the verb where Pick up is

failed = 0


def check(what, ok, detail=""):
    global failed
    failed += not ok
    print(("ok    " if ok else "FAIL  ") + what + (" — " + str(detail) if detail and not ok else ""), flush=True)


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

    def actor(self, a):
        return self.query(0, 3, a, "actor")

    def var(self, v):
        return self.query(0, 1, v, "var")["value"]

    def join(self, player, kid, frames=40):
        self.e.send(struct.pack("<cBB", b"J", player, kid))
        events = []
        target = self.e.count + frames
        while self.e.count < target:
            t, v = self.e.read()
            if t == "E":
                events.append(json.loads(v))
        return events

    def click(self, player, at, frames=20):
        self.e.send(struct.pack("<cBhhB", b"M", player, at[0], at[1], 1))
        self.wait(frames)

    def put(self, player, room, x, y, frames=40):
        self.e.send(struct.pack("<cBBBB", b"X", player, room, x, y))
        self.wait(frames)

    def shot(self, player, name):
        png(os.path.join(ROOT, "probe", name + ".png"), 320, 200, self.e.frames[player], self.e.pal)

    def screen_of(self, player, a):
        """Where actor a is on this player's screen, about the middle of the body."""
        st = self.query(player)
        cam = self.var(2)  # VAR_CAMERA_POS_X, in 8 pixel columns
        pos = self.actor(a)
        # Actor positions are in 8 pixel columns and 2 pixel rows.
        return (pos["x"] * 8 - (cam * 8 - 160), pos["y"] * 2 + 16 - 30), st

    def close(self):
        self.e.p.kill()


r = Run()
r.join(0, DAVE)
events = r.join(1, EDNA)
joined = [ev for ev in events if ev.get("ev") == "joined" and ev.get("player") == 1]
check("a player can be Nurse Edna", bool(joined) and joined[0]["kid"] == EDNA, events[-3:])
edna = r.actor(EDNA)
check("she starts in the kitchen", edna["room"] == KITCHEN, edna)
r.shot(1, "edna_1_kitchen")
check("nobody else can be her", any(ev.get("ev") == "rejected" for ev in r.join(2, EDNA)))

# Her verbs are a kid's, but for Capture where Pick up is: the verb area
# differs from a kid's only in that one place.
verbs_edna = bytes(r.e.frames[1][152 * 320:176 * 320])
verbs_dave = bytes(r.e.frames[0][152 * 320:176 * 320])
diff_x = {i % 320 for i in range(len(verbs_edna)) if verbs_edna[i] != verbs_dave[i]}
check("she has a kid's verbs, with Capture in the place of Pick up",
      bool(diff_x) and min(diff_x) >= 120 and max(diff_x) < 184, sorted(diff_x)[:5] + sorted(diff_x)[-5:])

# Dave walks in; Edna catches him.
r.put(0, KITCHEN, 50, 56)
at, _ = r.screen_of(1, DAVE)
r.shot(1, "edna_2_dave_in")
r.click(1, CAPTURE)
r.shot(1, "edna_3_capture_chosen")
line_before = bytes(r.e.frames[1][144 * 320:152 * 320])
r.e.send(struct.pack("<cBhhB", b"M", 1, at[0], at[1], 0))
r.wait(10)
r.shot(1, "edna_3b_hover")
check("with Capture chosen, the kid under the mouse is named on the sentence line",
      bytes(r.e.frames[1][144 * 320:152 * 320]) != line_before)
r.click(1, at, 5)
caught_at = None
for i in range(80):
    r.wait(10)
    if r.actor(DAVE)["room"] == DUNGEON:
        caught_at = i
        break
r.shot(1, "edna_4_dungeon")
check("Capture on a kid takes them to the dungeon", caught_at is not None, r.actor(DAVE))

home = None
for i in range(120):
    r.wait(10)
    a = r.actor(EDNA)
    if a["room"] == EDNAS_ROOM and not r.query(1)["cutscene"]:
        home = a
        break
check("afterwards Edna is in her room", home is not None, r.actor(EDNA))
r.wait(60)
r.shot(1, "edna_5_home")
check("her player sees her room", r.query(1)["view"] == EDNAS_ROOM, r.query(1))
check("Dave's player sees the dungeon", r.query(0)["view"] == DUNGEON, r.query(0))

# Nothing in the game moves her while she is a player: a kid walking into her room does not set her chasing.
before = r.actor(EDNA)
r.put(0, EDNAS_ROOM, 10, 60)
r.wait(200)
after = r.actor(EDNA)
# (Being stood on the floor of the room when it is drawn may shift her a row or two.)
check("a kid walking into her room does not move her",
      after["room"] == before["room"] and after["x"] == before["x"] and abs(after["y"] - before["y"]) <= 4 and not after["moving"],
      (before, after))
check("nor get caught by the game", r.actor(DAVE)["room"] == EDNAS_ROOM, r.actor(DAVE))

# The Green Tentacle on the stairs stops an unfed kid but lets Edna by.
STAIRCASE, TOP_HALL, STAIRS_UP = 12, 38, 457
r.put(0, STAIRCASE, 60, 56)
r.e.send(struct.pack("<cBBHH", b"S", 0, 13, STAIRS_UP, 0))
r.wait(300)
check("the Green Tentacle stops a kid who has not fed him", r.actor(DAVE)["room"] == STAIRCASE, r.actor(DAVE))
r.put(1, STAIRCASE, 60, 56)
r.e.send(struct.pack("<cBBHH", b"S", 1, 13, STAIRS_UP, 0))
r.wait(300)
check("but lets Edna by", r.actor(EDNA)["room"] == TOP_HALL, r.actor(EDNA))

# When her player leaves, the game looks after her again.
r.e.send(struct.pack("<cB", b"L", 1))
r.wait(40)
check("when her player leaves she goes off, as the game has her do", r.actor(EDNA)["room"] == 0, r.actor(EDNA))
r.close()

# Weird Ed never catches Edna. His watch for intruders, run in Edna's turn,
# names her as the intruder; he goes after the kid with her instead.
ED, EDS_ROOM = 11, 26
r = Run()
r.join(0, DAVE)
r.join(1, EDNA)
ed = r.actor(ED)
r.put(1, ed["room"], ed["x"] + 6, ed["y"])
r.e.send(struct.pack("<cBB", b"R", 1, 91))
r.wait(400)
check("Ed leaves Edna be when she is alone with him", r.actor(EDNA)["room"] == ed["room"] and not r.query(1)["cutscene"],
      (r.actor(EDNA), r.query(1)))
r.put(0, ed["room"], ed["x"] - 6, ed["y"])
r.e.send(struct.pack("<cBB", b"R", 1, 91))
r.wait(100)
# (Run by hand while Ed is at home, his capture does not get further than
# going after the kid; what matters is whom he goes after.)
check("with a kid there too, Ed goes after the kid instead",
      r.var(113) == DAVE and r.query(1, 4, 88, "script")["running"] == 1, (r.var(113), r.query(1, 4, 88, "script")))
check("and Edna is not caught", r.actor(EDNA)["room"] == ed["room"] and not r.query(1)["cutscene"], r.actor(EDNA))
r.close()

# Without Edna mode nobody can be her.
os.environ.pop("MANSION_MP_EDNA")
r = Run()
r.join(0, DAVE)   # (the world only runs while somebody is in it)
events = r.join(1, EDNA)
check("without Edna mode she cannot be picked", not any(ev.get("ev") == "joined" for ev in events))
r.close()

print("FAILED" if failed else "all good")
sys.exit(1 if failed else 0)
