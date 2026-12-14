#!/usr/bin/env python3
"""Drive the multiplayer engine directly (no web server) and dump frames as PNG.

Usage: engine_probe.py <outdir> <script>

<script> is a comma separated list of steps:
  j<player>:<kid>     join
  l<player>           leave
  w<frames>           wait until that many more frames were received (any player)
  c<player>:<x>:<y>   left click at screen position
  r<player>:<x>:<y>   right click
  m<player>:<x>:<y>   move the mouse
  k<player>:<code>    key press
  s<player>:<name>    save the latest frame of that player as <name>.png
"""
import os
import struct
import subprocess
import sys
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def png(path, w, h, pixels, pal):
    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + pixels[y * w:(y + 1) * w] for y in range(h))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 3, 0, 0, 0)))
        f.write(chunk(b"PLTE", pal))
        f.write(chunk(b"IDAT", zlib.compress(raw)))
        f.write(chunk(b"IEND", b""))


class Engine:
    def __init__(self):
        env = dict(os.environ, MANSION_MP="1")
        rfd, wfd = os.pipe()
        os.set_inheritable(wfd, True)

        def to_fd3():
            os.dup2(wfd, 3)

        # A configuration file of its own: the engine rewrites it on exit,
        # so runs side by side must not share one.
        import tempfile
        self.tmp = tempfile.mkdtemp(prefix="mansion-probe-")
        import atexit
        import shutil
        atexit.register(shutil.rmtree, self.tmp, True)
        ini = os.path.join(self.tmp, "scummvm.ini")
        with open(ini, "w") as f:
            f.write("[scummvm]\n\n[maniac]\nplatform=pc\ngameid=maniac\nlanguage=en\nextra=V2\n"
                    "path=%s\nengineid=scumm\n" % os.path.join(ROOT, "mansiond"))
        # The engine takes the game's directory as its only argument.
        # MANSION_REFERENCE=1 runs the ScummVM-based engine the port was
        # made from instead (if it has been built in build/), for comparing.
        engine = os.environ.get("MANSION_ENGINE") or os.path.join(ROOT, "engine-rs", "target", "release", "mansion-engine")
        if os.environ.get("MANSION_REFERENCE"):
            argv = [os.path.join(ROOT, "build", "scummvm"), "-c", ini, "maniac"]
        else:
            argv = [engine, os.path.join(ROOT, "mansiond")]
        # Lock-step mode: the engine runs a tick only when told to, which
        # makes a run repeatable. Every write is logged so that the same
        # run can be fed to another engine, and what comes back is traced.
        self.step = bool(os.environ.get("MANSION_STEP"))
        self.outstanding = 0
        self.cmdlog = open(os.environ["MANSION_CMDLOG"], "wb") if os.environ.get("MANSION_CMDLOG") else None
        self.trace = open(os.environ["MANSION_TRACE"], "w") if os.environ.get("MANSION_TRACE") else None
        if self.step:
            env.update(MANSION_MP_STEP="1", MANSION_MP_DEBUG="1")
            env.setdefault("MANSION_MP_SEED", "12345")
        self.p = subprocess.Popen(
            argv,
            stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, env=env, cwd=ROOT,
            preexec_fn=to_fd3, close_fds=False)
        os.close(wfd)
        self.out = os.fdopen(rfd, "rb")
        self.pal = bytes(768)
        self.frames = {}
        self.meta = {}
        self.count = 0
        self.audio = []   # (frame count, room, pcm bytes)

    def read(self):
        while True:
            if self.step and self.outstanding == 0 and self.ready:
                self.outstanding = 1
                self.send(b"G\x01")
            hdr = self.out.read(4)
            if len(hdr) < 4:
                raise SystemExit("engine exited")
            (n,) = struct.unpack("<I", hdr)
            body = self.out.read(n)
            t = body[0:1]
            if self.trace:
                import hashlib
                if t == b"E":
                    self.trace.write("E %s\n" % body[1:].decode())
                else:
                    self.trace.write("%s %s %s\n" % (t.decode(), body[1:5].hex(), hashlib.sha1(body).hexdigest()[:16]))
            if t == b"E" and body.startswith(b'E{"ev":"ready"'):
                self.ready = True
            if t == b"E" and body.startswith(b'E{"ev":"tick"'):
                self.outstanding = 0
                if self.on_tick:
                    self.on_tick()
                    return "T", None
                continue
            break
        if t == b"E":
            print("event:", body[1:].decode())
            return "E", body[1:].decode()
        if t == b"P":
            self.pal = body[1:]
        if t == b"A":
            self.audio.append((self.count, body[1], body[4:]))
        if t == b"R":
            # a room's whole background, for the map
            w, h = struct.unpack("<HH", body[2:6])
            self.pictures[body[1]] = (w, h, body[6:])
        if t == b"F":
            self.frames[body[1]] = body[5:]
            self.meta[body[1]] = (body[2], body[3])
            self.count += 1
        return t.decode(), None

    ready = False
    pictures = {}
    on_tick = None   # called after every tick of a lock-step run

    def send(self, data):
        if self.cmdlog:
            self.cmdlog.write(struct.pack("<H", len(data)) + data)
            self.cmdlog.flush()
        self.p.stdin.write(data)
        self.p.stdin.flush()


def main():
    outdir, script = sys.argv[1], sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    e = Engine()
    while True:
        t, v = e.read()
        if t == "E" and "ready" in v:
            break
    for step in script.split(","):
        op, args = step[0], step[1:].split(":")
        if op == "j":
            e.send(struct.pack("<cBB", b"J", int(args[0]), int(args[1])))
        elif op == "t":
            text = args[1].replace("_", " ").encode("latin-1")
            e.send(struct.pack("<cBB", b"T", int(args[0]), len(text)) + text)
        elif op == "X":
            # debug: move player's kid: X<player>:<room>:<x>:<y>
            e.send(struct.pack("<cBBBB", b"X", *[int(a) for a in args]))
        elif op == "S":
            # debug: run a sentence: S<player>:<verb>:<objA>[:<objB>]
            objb = int(args[3]) if len(args) > 3 else 0
            e.send(struct.pack("<cBBHH", b"S", int(args[0]), int(args[1]), int(args[2]), objb))
        elif op == "Z":
            e.send(struct.pack("<cB", b"Z", int(args[0])))
        elif op == "d":
            e.send(struct.pack("<cB", b"D", 0))
        elif op == "l":
            e.send(struct.pack("<cB", b"L", int(args[0])))
        elif op == "w":
            target = e.count + int(args[0])
            while e.count < target:
                e.read()
        elif op in "crm":
            btn = {"c": 1, "r": 2, "m": 0}[op]
            e.send(struct.pack("<cBhhB", b"M", int(args[0]), int(args[1]), int(args[2]), btn))
        elif op == "k":
            e.send(struct.pack("<cBB", b"K", int(args[0]), int(args[1])))
        elif op == "x":
            # random play: every few frames each joined player clicks somewhere
            import random
            rnd = random.Random(int(args[1]) if len(args) > 1 else 1)
            target = e.count + int(args[0])
            nxt = e.count
            while e.count < target:
                e.read()
                if e.count >= nxt:
                    nxt = e.count + 12
                    for pl in list(e.frames.keys()):
                        if rnd.random() < 0.5:
                            x, y = rnd.randrange(320), rnd.randrange(150, 176)
                        else:
                            x, y = rnd.randrange(320), rnd.randrange(20, 140)
                        e.send(struct.pack("<cBhhB", b"M", pl, x, y, 1))
                        if rnd.random() < 0.4:
                            e.send(struct.pack("<cBhhB", b"M", pl, x, y, 1))
        elif op == "R":
            # room sweep: like "x", but players also get dropped into random rooms
            import random
            rnd = random.Random(int(args[1]) if len(args) > 1 else 1)
            rooms = [int(f[5:7]) for f in sorted(os.listdir(os.path.join(ROOT, "dumps"))) if f.startswith("room-")]
            rooms = [r for r in rooms if r not in (45, 47, 30)]
            target = e.count + int(args[0])
            nxt = e.count
            step = 0
            visited = set()
            while e.count < target:
                e.read()
                if e.count >= nxt:
                    nxt = e.count + 12
                    step += 1
                    players = [pl for pl in e.frames.keys() if pl != 255]
                    for pl in players:
                        if step % 8 == pl % 8:
                            room = rnd.choice(rooms)
                            visited.add(room)
                            e.send(struct.pack("<cBBBB", b"X", pl, room, rnd.randrange(5, 35), rnd.randrange(50, 64)))
                            continue
                        if rnd.random() < 0.5:
                            x, y = rnd.randrange(320), rnd.randrange(150, 176)
                        else:
                            x, y = rnd.randrange(320), rnd.randrange(20, 140)
                        e.send(struct.pack("<cBhhB", b"M", pl, x, y, 1))
                        if rnd.random() < 0.5:
                            e.send(struct.pack("<cBhhB", b"M", pl, x, y, 1))
            print("rooms visited:", len(visited), "of", len(rooms))
        elif op == "s":
            p = int(args[0])
            png(os.path.join(outdir, args[1] + ".png"), 320, 200, e.frames[p], e.pal)
            print("saved", args[1], "cursor/room:", e.meta[p])
    if e.audio:
        import wave
        pcm = b"".join(a[2] for a in e.audio)
        with wave.open(os.path.join(outdir, "audio.wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(22050)
            w.writeframes(pcm)
        vals = struct.unpack("<%dh" % (len(pcm) // 2), pcm)
        rooms = sorted(set(a[1] for a in e.audio))
        print("audio: %d chunks, %.1fs, peak %d, rooms %s, first at frame %d" % (
            len(e.audio), len(vals) / 22050.0, max(abs(v) for v in vals), rooms, e.audio[0][0]))
    else:
        print("audio: none")
    e.p.kill()


if __name__ == "__main__":
    main()
