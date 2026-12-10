#!/usr/bin/env python3
"""Enlarge part of a probe PNG: zoom.py out.png in.png x y w h scale"""
import os, sys
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'stitch.py')).read().split("out, cols")[0]
ns = {}
exec(src, ns)
out, inp = sys.argv[1], sys.argv[2]
x, y, w, h, s = [int(a) for a in sys.argv[3:8]]
pal, rows = ns['read'](inp)
res = []
for r in rows[y:y + h]:
    line = b"".join(bytes([b]) * s for b in r[x:x + w])
    res += [line] * s
ns['write'](out, w * s, h * s, res, pal)
