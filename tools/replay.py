#!/usr/bin/env python3
"""Feed a recorded run (MANSION_CMDLOG of a lock-step run) to an engine and
trace what comes back.

Usage: replay.py <cmdlog> <trace-out> [--frames <dir> --at <message-number>]

Set MANSION_ENGINE to try an engine other than the reference one. Two
traces of the same log from two engines should be the same line for line.
With --frames, the frames of every player are saved as PNG when the given
trace line is reached.
"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_STEP"] = "1"
os.environ.pop("MANSION_CMDLOG", None)
os.environ["MANSION_TRACE"] = sys.argv[2]
from engine_probe import Engine, png  # noqa: E402

log = open(sys.argv[1], "rb").read()
frames_dir = sys.argv[sys.argv.index("--frames") + 1] if "--frames" in sys.argv else None
at = int(sys.argv[sys.argv.index("--at") + 1]) if "--at" in sys.argv else -1

e = Engine()
e.step = False          # we grant the ticks ourselves, as recorded
lines = 0


def read():
    global lines
    hdr = e.out.read(4)
    if len(hdr) < 4:
        return None
    (n,) = struct.unpack("<I", hdr)
    body = e.out.read(n)
    lines += 1
    import hashlib
    t = body[0:1]
    if t == b"E":
        e.trace.write("E %s\n" % body[1:].decode())
    else:
        e.trace.write("%s %s %s\n" % (t.decode(), body[1:5].hex(), hashlib.sha1(body).hexdigest()[:16]))
    if t == b"P":
        e.pal = body[1:]
    if t == b"F":
        e.frames[body[1]] = body[5:]
    if frames_dir and lines == at:
        os.makedirs(frames_dir, exist_ok=True)
        for player, px in e.frames.items():
            png(os.path.join(frames_dir, "p%d.png" % player), 320, 200, px, e.pal)
        e.trace.flush()
        e.p.kill()
        sys.exit(0)
    return body


while True:
    body = read()
    if body is None or body.startswith(b'E{"ev":"ready"'):
        break
pos = 0
while pos < len(log):
    (n,) = struct.unpack_from("<H", log, pos)
    data = log[pos + 2:pos + 2 + n]
    pos += 2 + n
    e.p.stdin.write(data)
    e.p.stdin.flush()
    if data[:1] == b"G":
        while True:
            body = read()
            if body is None:
                sys.exit("engine exited at line %d" % lines)
            if body.startswith(b'E{"ev":"tick"'):
                break
e.trace.flush()
e.p.kill()
print("%d lines" % lines)
