#!/usr/bin/env python3
"""Quick check of the scripted play helpers: get the front door key."""
from play import World

w = World()
w.join(5)
print(w.state(5))
w.tp(5, 1, 45, 60)
w.do(5, 'pull', 54)
w.do(5, 'pick_up', 55)
w.has(5, 55, 'Bernard has the front door key')
print(w.state(5), w.var(97), w.obj(55), w.actor(5))
w.close()
