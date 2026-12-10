#!/usr/bin/env python3
"""Debug aid: watch the keypad variables while entering a code at the lab door."""
import struct
import sys
from play import World

code = [int(c) for c in (sys.argv[1] if len(sys.argv) > 1 else "9999")]
DIGITS = {0: (19, 12), 1: (16, 6), 2: (19, 6), 3: (22, 6), 4: (16, 8), 5: (19, 8),
          6: (22, 8), 7: (16, 10), 8: (19, 10), 9: (22, 10)}
w = World()
w.join(3)
w.tp(3, 2, 20, 60)
w.do(3, 'pick_up', 141)
w.tp(3, 4, 30, 62)
w.do(3, 'use', 161, 141)
w.do(3, 'use', 162, 141)
w.do(3, 'open', 160)
w.e.send(struct.pack("<cBBHH", b"S", 0, 1, 163, 0))
w.until('keypad', lambda: w.var(69) == 1, limit=3000)
for d in code:
    w.until("ready", lambda: w.var(68) == 255, limit=2000, step=2)
    cx, cy = DIGITS[d]
    w.e.send(struct.pack("<cBhhB", b"M", 0, (cx - 20 + 20) * 8 + 8, cy * 8 + 20, 1))
    for i in range(6):
        w.wait(2)
        print(d, 'v68', w.var(68), 'v67', w.var(67), 'v69', w.var(69), 'v63-66', [w.var(n) for n in (63, 64, 65, 66)])
w.wait(60)
print('door 163', w.obj(163), 'v67', w.var(67))
w.shot(3, 'keypad_after')
w.close()
