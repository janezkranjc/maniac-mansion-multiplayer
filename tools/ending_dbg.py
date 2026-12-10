#!/usr/bin/env python3
"""Debug aid: start an ending script directly (63 win, 62 lose) with two
players in different rooms and watch what happens."""
import struct
import sys
from play import World

script = int(sys.argv[1]) if len(sys.argv) > 1 else 63
frames = int(sys.argv[2]) if len(sys.argv) > 2 else 6000
w = World()
w.join(3)
w.join(5)
w.tp(5, 21, 20, 60)
w.tp(3, 51, 20, 60) if script == 63 and False else w.tp(3, 10, 20, 60)
w.e.send(struct.pack("<cBB", b"R", 0, script))
try:
    for i in range(frames // 500):
        w.wait(500)
        w.shot(3, 'end_%d_a' % i)
        w.shot(5, 'end_%d_b' % i)
    w.e.send(b'D\x00')
    w.wait(5)
    print('still running after', frames, 'frames; reset events:', [e for e in w.events if e.get('ev') == 'reset'])
except SystemExit:
    print('engine exited; reset events:', [e for e in w.events if e.get('ev') == 'reset'])
w.close()
