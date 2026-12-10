#!/usr/bin/env python3
"""Pictures of what one player sees of two players of the same kid."""
import json, os, struct, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.update(MANSION_MP_FAST="1", MANSION_MP_DEBUG="1", MANSION_MP_DUPES="1")
from engine_probe import Engine, png, ROOT  # noqa: E402

e = Engine()
events = []

def pump():
    t, v = e.read()
    if t == "E":
        events.append(json.loads(v))
        return events[-1]

def wait(n):
    target = e.count + n
    while e.count < target:
        pump()

def shot(player, name):
    png(os.path.join(ROOT, "probe", name + ".png"), 320, 200, e.frames[player], e.pal)

while True:
    ev = pump()
    if ev and ev.get("ev") == "ready":
        break
for player, kid in ((0, 5), (1, 5), (2, 3)):
    e.send(struct.pack("<cBB", b"J", player, kid))
    wait(20)
for player, x in ((0, 30), (1, 20), (2, 40)):
    e.send(struct.pack("<cBBBB", b"X", player, 1, x, 60))
    wait(30)
wait(60)
shot(2, "twins_plain")
# Dave takes the key, chooses "Give", the key, and points at each Bernard.
for verb, obj in ((10, 54), (14, 55)):
    e.send(struct.pack("<cBBHH", b"S", 2, verb, obj, 0))
    wait(150)
e.send(struct.pack("<cBBBB", b"X", 2, 1, 40, 60))
wait(60)
shot(2, "twins_key")
def click(x, y):
    e.send(struct.pack("<cBhhB", b"M", 2, x, y, 0)); wait(6)
    e.send(struct.pack("<cBhhB", b"M", 2, x, y, 1)); wait(6)
    e.send(struct.pack("<cBhhB", b"M", 2, x, y, 0)); wait(10)
click(10, 172)
click(int(sys.argv[3]) if len(sys.argv) > 3 else 20, int(sys.argv[4]) if len(sys.argv) > 4 else 188)
for name, x in (("twins_point_a", int(sys.argv[1])), ("twins_point_b", int(sys.argv[2]))):
    e.send(struct.pack("<cBhhB", b"M", 2, x, 100, 0))
    wait(30)
    shot(2, name)
# and gives it to the one on the left
click(int(sys.argv[2]), 100)
shot(2, "twins_sentence")
click(int(sys.argv[2]), 100)
wait(250)
shot(2, "twins_given")
shot(1, "twins_given_b2")
shot(0, "twins_given_b1")
# Bernard 2 says something; Dave and Bernard see it.
text = b"I am the second one"
e.send(struct.pack("<cBB", b"T", 1, len(text)) + text)
wait(25)
shot(2, "twins_talk_dave")
shot(0, "twins_talk_bernard")
e.p.kill()
