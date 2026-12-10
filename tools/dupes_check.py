#!/usr/bin/env python3
"""Several players playing the same kid in one world."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_MP_FAST"] = "1"
os.environ["MANSION_MP_DEBUG"] = "1"
os.environ["MANSION_MP_DUPES"] = "1"
from engine_probe import Engine, png, ROOT  # noqa: E402

e = Engine()
events = []
failed = 0


def pump():
    t, v = e.read()
    if t == "E":
        events.append(json.loads(v))
        return events[-1]


def wait(n):
    target = e.count + n
    while e.count < target:
        pump()


def query(player, kind=0, ident=0, name="state"):
    e.send(struct.pack("<cBBH", b"Q", player, kind, ident))
    while True:
        ev = pump()
        if ev and ev.get("ev") == name:
            return ev


def check(what, ok):
    global failed
    failed += not ok
    print(("ok    " if ok else "FAIL  ") + what, flush=True)


def shot(player, name):
    png(os.path.join(ROOT, "probe", name + ".png"), 320, 200, e.frames[player], e.pal)


def sentence(player, verb, a, b=0, frames=200):
    e.send(struct.pack("<cBBHH", b"S", player, verb, a, b))
    wait(frames)


while True:
    ev = pump()
    if ev and ev.get("ev") == "ready":
        break

# Three Bernards and a Dave.
for player, kid in ((0, 5), (1, 5), (2, 5), (3, 3)):
    e.send(struct.pack("<cBB", b"J", player, kid))
    wait(20)
joined = [ev for ev in events if ev.get("ev") == "joined"]
check("three Bernards and a Dave joined", [(j["player"], j["kid"]) for j in joined] == [(0, 5), (1, 5), (2, 5), (3, 3)])
wait(30)
shot(3, "dupes_dave_view")
shot(1, "dupes_bernard2_view")

# Each one walks on their own.
before = [query(p) for p in range(3)]
e.send(struct.pack("<cBhhB", b"M", 1, 250, 130, 1))
wait(120)
after = [query(p) for p in range(3)]
check("the second Bernard walks", after[1]["x"] != before[1]["x"])
check("the other Bernards stay put", after[0]["x"] == before[0]["x"] and after[2]["x"] == before[2]["x"])
shot(3, "dupes_dave_view2")

# They can be in different rooms, and each carries their own things.
e.send(struct.pack("<cBBBB", b"X", 0, 1, 45, 60))
wait(30)
sentence(0, 10, 54)
sentence(0, 14, 55)
s = [query(p) for p in range(4)]
check("first Bernard is at the front door, the others outside", s[0]["room"] == 1 and s[1]["room"] == 44 and s[2]["room"] == 44)
check("first Bernard picked up the key", 55 in s[0]["inv"] and query(0, 2, 55, "obj")["owner"] == 5)
check("nobody else has it", all(55 not in s[p]["inv"] for p in (1, 2, 3)))
shot(0, "dupes_bernard1_room1")
wait(100)
check("it stays his", 55 in query(0)["inv"] and 55 not in query(1)["inv"] and 55 not in query(2)["inv"])

# Each of them is somebody else to the others: they can be told apart and
# handed things one by one.
e.send(struct.pack("<cBBBB", b"X", 3, 1, 40, 60))
wait(30)
e.send(struct.pack("<cBBBB", b"X", 1, 1, 36, 60))
wait(60)


def slot(viewer, other):
    return query(viewer, 5, other, "slot")


d0, d1, d2 = slot(3, 0), slot(3, 1), slot(3, 2)
check("to Dave the two Bernards in the room are two different characters",
      d0["value"] > 0 and d1["value"] > 0 and d0["value"] != d1["value"])
check("they are called Bernard and Bernard 2", d0["name"] == "Bernard" and d1["name"] == "Bernard 2" and d2["name"] == "Bernard 3")
check("each Bernard is himself in his own view", slot(0, 0)["value"] == 5 and slot(1, 1)["value"] == 5 and slot(2, 2)["value"] == 5)
sentence(0, 3, 55, slot(0, 3)["value"], 300)
check("Bernard gave Dave the key", 55 in query(3)["inv"] and all(55 not in query(p)["inv"] for p in range(3)))
sentence(3, 3, 55, slot(3, 1)["value"], 300)
check("Dave gave it to Bernard 2, not to Bernard", 55 in query(1)["inv"] and 55 not in query(0)["inv"] and 55 not in query(3)["inv"])
sentence(1, 3, 55, slot(1, 0)["value"], 300)
check("Bernard 2 gave it to Bernard", 55 in query(0)["inv"] and 55 not in query(1)["inv"])
sentence(0, 3, 55, slot(0, 1)["value"], 300)
check("and Bernard gave it back", 55 in query(1)["inv"] and 55 not in query(0)["inv"] and query(0, 2, 55, "obj")["owner"] == 5)
shot(3, "dupes_dave_room1")
e.send(struct.pack("<cB", b"L", 0))
wait(40)
check("Bernard left; Bernard 2 keeps the key", 55 in query(1)["inv"])

# One Bernard dies: the other carries on, and keeps what he carries.
e.send(struct.pack("<cB", b"Z", 2))
for _ in range(3000):
    wait(10)
    if any(ev.get("ev") == "died" for ev in events):
        break
wait(60)
check("the third Bernard died", any(ev.get("ev") == "died" and ev["player"] == 2 for ev in events))
s1 = query(1)
check("the second Bernard is alive and can act", s1["costume"] == 5 and s1["userput"] > 0 and s1["room"] == 1)
check("he still has the key", 55 in s1["inv"] and query(0, 2, 55, "obj")["owner"] == 5)
check("no death is counted and no tombstone stands", query(0, 1, 97, "var")["value"] == 0)
before = s1["x"]
e.send(struct.pack("<cBhhB", b"M", 1, 60, 130, 1))
wait(150)
check("he can still walk", query(1)["x"] != before)

# Bernard can be picked again straight away, and starts with nothing.
e.send(struct.pack("<cBB", b"J", 0, 5))
wait(40)
s0 = query(0)
check("a new Bernard can join after the death", s0["costume"] == 5 and s0["room"] == 44)
check("the new Bernard carries nothing", s0["inv"] == [] and 55 in query(1)["inv"])
shot(3, "dupes_dave_view3")

# A Bernard who dies leaves his things in the package; so does one who leaves.
events.clear()
e.send(struct.pack("<cB", b"Z", 1))
for _ in range(3000):
    wait(10)
    if any(ev.get("ev") == "died" for ev in events):
        break
wait(60)
check("the key of a Bernard who died is in the package", query(0, 2, 55, "obj")["owner"] == 12 and query(0)["inv"] == [])
check("the Bernard left over is alive", query(0)["costume"] == 5 and query(0)["userput"] > 0)
e.send(struct.pack("<cBB", b"J", 1, 5))
wait(40)
e.send(struct.pack("<cBBBB", b"X", 1, 20, 60, 60))
wait(30)
sentence(1, 14, 215)
got = query(1)["inv"]
check("a Bernard picked something up again", len(got) > 0 and query(0)["inv"] == [])
e.send(struct.pack("<cB", b"L", 1))
wait(40)
check("it goes to the package when he leaves, though a Bernard remains",
      len(got) > 0 and query(0, 2, got[0], "obj")["owner"] == 12 and query(0)["inv"] == [])
e.send(struct.pack("<cB", b"L", 0))
wait(20)

# A crowd: twenty more players on two kids, all over the house.
import random
rnd = random.Random(4)
for player in range(4, 24):
    e.send(struct.pack("<cBB", b"J", player, 3 if player % 2 else 6))
    wait(3)
wait(50)
rooms = [int(f[5:7]) for f in sorted(os.listdir(os.path.join(ROOT, "dumps"))) if f.startswith("room-")]
rooms = [r for r in rooms if r not in (45, 47, 30, 51)]
target = e.count + 12000
step = 0
while e.count < target:
    pump()
    step += 1
    if step % 40 == 0:
        p = rnd.randrange(3, 24)
        if rnd.random() < 0.25:
            e.send(struct.pack("<cBBBB", b"X", p, rnd.choice(rooms), rnd.randrange(5, 35), rnd.randrange(50, 64)))
        else:
            e.send(struct.pack("<cBhhB", b"M", p, rnd.randrange(320), rnd.randrange(20, 176), 1))
check("a crowd of 21 players ran without the engine stopping", query(3)["costume"] in (3, 8))
shot(3, "dupes_crowd")

e.p.kill()
print("all checks passed" if not failed else "%d check(s) failed" % failed)
sys.exit(1 if failed else 0)
