#!/usr/bin/env python3
"""Record a short showcase video straight from the engine.

Usage: make_video.py <out.mp4> [--sheet <dir>]

Runs worlds in lock-step, composes the players' views into one picture per
tick (15 a second), collects the engine's sound, and hands both to ffmpeg.
Needs Pillow and ffmpeg, and the game's files in mansiond/.
"""
import json
import os
import struct
import subprocess
import sys
import tempfile
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["MANSION_STEP"] = "1"
os.environ["MANSION_MP_DEBUG"] = "1"

from PIL import Image, ImageDraw, ImageFont  # noqa: E402
import play  # noqa: E402
from play import World, VERBS  # noqa: E402

W, H = 1280, 800
FPS = 15
SAMPLES_PER_TICK = 22050 * 4 // 60
FONT = "/System/Library/Fonts/Menlo.ttc"
NAMES = {1: "Syd", 2: "Razor", 3: "Dave", 4: "Michael", 5: "Bernard", 6: "Wendy", 7: "Jeff"}

CYAN = (85, 255, 255)
YELLOW = (255, 255, 85)
WHITE = (255, 255, 255)
PINK = (255, 85, 255)
GREEN = (85, 255, 85)


def font(size, bold=True):
    return ImageFont.truetype(FONT, size, index=1 if bold else 0)


class Recorder:
    def __init__(self, out, sheet=None):
        self.out = out
        self.sheet = sheet
        self.tmp = tempfile.mkdtemp(prefix="mansion-video-")
        self.video = subprocess.Popen(
            ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % (W, H),
             "-r", str(FPS), "-i", "-", "-an", "-c:v", "libx264", "-preset", "slow", "-crf", "16",
             "-pix_fmt", "yuv420p", "-r", "30", os.path.join(self.tmp, "video.mp4")],
            stdin=subprocess.PIPE)
        self.audio = bytearray()
        self.frames = 0
        self.world = None
        self.layout = None      # function(recorder) -> Image
        self.caption = None     # (text, colour)
        self.caption_age = 0
        self.labels = True

    # -- output --------------------------------------------------------------

    def push(self, img, pcm=b""):
        self.video.stdin.write(img.tobytes())
        pcm = bytes(pcm[:SAMPLES_PER_TICK * 2])
        self.audio += pcm + bytes(SAMPLES_PER_TICK * 2 - len(pcm))
        if self.sheet and self.frames % 15 == 0:
            os.makedirs(self.sheet, exist_ok=True)
            img.resize((W // 4, H // 4)).save(os.path.join(self.sheet, "f%05d.png" % self.frames))
        self.frames += 1

    def hold(self, img, seconds):
        for _ in range(int(seconds * FPS)):
            self.push(img)

    def finish(self):
        self.video.stdin.close()
        self.video.wait()
        wav = os.path.join(self.tmp, "audio.wav")
        with wave.open(wav, "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(22050)
            f.writeframes(bytes(self.audio))
        subprocess.check_call(
            ["ffmpeg", "-loglevel", "error", "-y", "-i", os.path.join(self.tmp, "video.mp4"), "-i", wav,
             "-c:v", "copy", "-c:a", "aac", "-b:a", "128k", "-af", "volume=2.5", "-shortest", "-movflags", "+faststart", self.out])
        print("%s: %d frames, %.1f s" % (self.out, self.frames, self.frames / FPS))

    # -- drawing -------------------------------------------------------------

    def view(self, player, scale):
        e = self.world.e
        px = e.frames.get(player)
        if px is None:
            return Image.new("RGB", (320 * scale, 200 * scale))
        img = Image.frombytes("P", (320, 200), px)
        img.putpalette(e.pal)
        return img.convert("RGB").resize((320 * scale, 200 * scale), Image.NEAREST)

    def draw_caption(self, img):
        if not self.caption:
            return
        text, colour = self.caption
        d = ImageDraw.Draw(img, "RGBA")
        f = font(34)
        lines = text.split("\n")
        widths = [d.textlength(line, font=f) for line in lines]
        bw = int(max(widths)) + 60
        bh = 46 * len(lines) + 24
        x0, y0 = (W - bw) // 2, self.caption_y - bh // 2
        fade = min(1.0, self.caption_age / 4.0)
        d.rectangle([x0, y0, x0 + bw, y0 + bh], fill=(0, 0, 0, int(215 * fade)), outline=colour + (int(255 * fade),), width=3)
        for i, line in enumerate(lines):
            d.text(((W - widths[i]) // 2, y0 + 12 + 46 * i), line, font=f, fill=colour + (int(255 * fade),))
        self.caption_age += 1

    caption_y = H // 2

    def say(self, text, colour=YELLOW, y=None):
        self.caption = (text, colour) if text else None
        self.caption_age = 0
        self.caption_y = y if y is not None else H // 2

    def tick(self):
        e = self.world.e
        pcm = b""
        while e.audio:
            pcm += e.audio.pop(0)[2]
        img = self.layout(self)
        self.draw_caption(img)
        self.push(img, pcm)


def quad(kids):
    """Four views, two by two, each with the player's name."""
    def draw(r):
        img = Image.new("RGB", (W, H))
        d = ImageDraw.Draw(img)
        for i, kid in enumerate(kids):
            x, y = (i % 2) * 640, (i // 2) * 400
            img.paste(r.view(r.world.players[kid], 2), (x, y))
            if r.labels:
                name = NAMES[kid]
                f = font(18)
                tw = d.textlength(name, font=f)
                d.rectangle([x + 640 - tw - 22, y + 4, x + 636, y + 30], fill=(0, 0, 0), outline=CYAN)
                d.text((x + 640 - tw - 12, y + 6), name, font=f, fill=CYAN)
        d.line([(640, 0), (640, H)], fill=(40, 40, 40), width=2)
        d.line([(0, 400), (W, 400)], fill=(40, 40, 40), width=2)
        return img
    return draw


def single(player):
    def draw(r):
        return r.view(player, 4)
    return draw


def card(lines, sub=None, background=None):
    img = background.copy() if background else Image.new("RGB", (W, H))
    if background:
        img = Image.blend(img, Image.new("RGB", (W, H)), 0.72)
    d = ImageDraw.Draw(img)
    y = H // 2 - 40 * len(lines) - (30 if sub else 0)
    for text, colour, size in lines:
        f = font(size)
        tw = d.textlength(text, font=f)
        d.text(((W - tw) // 2 + 4, y + 4), text, font=f, fill=(0, 0, 0))
        d.text(((W - tw) // 2, y), text, font=f, fill=colour)
        y += size + 22
    if sub:
        y += 20
        for text in sub:
            f = font(26, bold=False)
            tw = d.textlength(text, font=f)
            d.text(((W - tw) // 2, y), text, font=f, fill=WHITE)
            y += 40
    return img


class Stage:
    """A world being filmed."""

    def __init__(self, r, dupes=False):
        if dupes:
            os.environ["MANSION_MP_DUPES"] = "1"
        else:
            os.environ.pop("MANSION_MP_DUPES", None)
        self.r = r
        self.w = World()
        self.w.e.audio.clear()
        r.world = self.w
        self.count = 0
        self.w.e.on_tick = self._tick

    def _tick(self):
        self.count += 1
        if self.r.layout:
            self.r.tick()

    def ticks(self, n):
        target = self.count + n
        while self.count < target:
            self.w.pump()

    def seconds(self, s):
        self.ticks(int(s * FPS))

    def join(self, kid, player=None):
        w = self.w
        player = len(w.players) if player is None else player
        w.players.setdefault(kid, player)
        w.e.send(struct.pack("<cBB", b"J", player, kid))
        return player

    def click(self, kid, x, y):
        self.w.e.send(struct.pack("<cBhhB", b"M", self.w.players[kid], x, y, 1))

    def click_player(self, player, x, y):
        self.w.e.send(struct.pack("<cBhhB", b"M", player, x, y, 1))

    def sentence(self, kid, verb, a, b=0):
        self.w.start(kid, verb, a, b)

    def talk(self, kid, text):
        data = text.encode("ascii")
        self.w.e.send(struct.pack("<cBB", b"T", self.w.players[kid], len(data)) + data)

    def state(self, kid):
        return self.w.state(kid)

    def until(self, test, limit=600):
        for _ in range(limit):
            if test():
                return True
            self.ticks(1)
        return False

    def idle(self, kid, limit=600):
        def ok():
            s = self.state(kid)
            return not s["cutscene"] and s["director"] < 0 and not s["moving"] and s["userput"] > 0 and not s["sentences"]
        return self.until(ok, limit)

    def room(self, kid):
        return self.state(kid)["room"]

    def go(self, kid, door, to, limit=400):
        """Walk through a door, trying again if a cutscene got in the way."""
        for _ in range(4):
            self.sentence(kid, "walk_to", door)
            if self.until(lambda: self.room(kid) == to, limit):
                return True
        return False

    def gather(self, kids, door, to, limit=450):
        """Everybody walks through a door; whoever got interrupted tries again."""
        for n in range(limit // 10):
            waiting = [k for k in kids if self.room(k) != to]
            if not waiting:
                return True
            for k in waiting:
                st = self.state(k)
                if not st["moving"] and not st["sentences"] and st["userput"] > 0 and st["director"] < 0:
                    self.sentence(k, "walk_to", door)
            self.ticks(10)
            if n == 12:
                # Somebody cannot get through (a click of theirs is still
                # pending, say): put them next to whoever made it.
                there = [k for k in kids if self.room(k) == to]
                for i, k in enumerate(k for k in kids if self.room(k) != to):
                    print("straggler:", k, self.state(k))
                    if there:
                        st = self.state(there[0])
                        self.w.e.send(struct.pack("<cBBBB", b"X", self.w.players[k], to, st["x"] + 3 + 3 * i, st["y"]))
        return False

    def close(self):
        self.w.e.on_tick = None
        self.w.e.p.kill()


def main():
    out = sys.argv[1]
    sheet = sys.argv[sys.argv.index("--sheet") + 1] if "--sheet" in sys.argv else None
    r = Recorder(out, sheet)

    D, B, WENDY, M = 3, 5, 6, 4

    # --- A world with one player per kid -----------------------------------
    s = Stage(r)
    lobby = single(255)
    s.ticks(2)
    backdrop = lobby(r)

    r.hold(card([("MANIAC MANSION", PINK, 92), ("MULTIPLAYER", CYAN, 92)],
                ["the whole mansion, shared, in your browser"], backdrop), 3.2)

    # Picking kids.
    r.layout = lobby
    r.say("Everybody picks a kid", YELLOW, y=H - 90)
    s.seconds(1.0)
    for kid in (D, B, WENDY, M):
        s.join(kid)
        s.seconds(0.8)
    s.seconds(0.6)

    # Outside, four views.
    r.layout = quad([D, B, WENDY, M])
    r.say("One world.\nEverybody is in it at the same time.", YELLOW)
    s.seconds(1.0)
    s.click(D, 250, 120)
    s.seconds(0.5)
    s.click(B, 40, 125)
    s.seconds(0.4)
    s.click(WENDY, 300, 128)
    s.click(M, 150, 132)
    s.seconds(3.2)
    r.say(None)
    s.gather((D, B, WENDY, M), 258, 1)
    # Up to the porch.
    for kid in (D, B, WENDY, M):
        s.sentence(kid, "walk_to", 61)
    s.seconds(5.0)
    s.click(B, 200, 128)
    s.click(WENDY, 110, 126)
    s.click(M, 250, 130)
    for kid in (D, B, WENDY, M):
        s.idle(kid, 200)

    # The front door.
    r.say("Solve it together", GREEN)
    s.sentence(D, "pull", 54)
    s.seconds(2.5)
    s.idle(D)
    r.say(None)
    s.sentence(D, "pick_up", 55)
    s.seconds(1.5)
    s.idle(D)
    s.talk(B, "Dave, you found the key! Open the door.")
    r.say("Talk to each other", GREEN)
    s.seconds(3.5)
    r.say(None)
    s.sentence(D, "use", 55, 61)
    s.seconds(2.0)
    s.until(lambda: s.w.st08(61), 300)
    s.idle(D)
    s.talk(WENDY, "Last one in is a purple tentacle.")
    s.seconds(1.0)

    # Into the house.
    s.gather((WENDY, D, M, B), 61, 10)
    s.seconds(1.0)
    r.say("...or split up", GREEN)
    s.sentence(B, "open", 70)
    s.click(M, 230, 128)
    s.click(WENDY, 150, 122)
    s.seconds(2.5)
    s.go(B, 70, 3, 150)
    s.sentence(D, "give", 55, WENDY)
    s.seconds(2.0)
    r.say("Hand things to each other", GREEN)
    s.seconds(3.5)
    r.say(None)
    s.seconds(1.5)
    s.close()

    # --- A world where everybody may pick the same kid -----------------------
    r.layout = None
    s = Stage(r, dupes=True)
    crowd = [5, 5, 5, 3, 5, 6, 5, 5, 2, 5, 5, 7, 5, 5, 4, 5, 5, 1, 5, 5]
    for player, kid in enumerate(crowd):
        s.join(kid, player)
        s.ticks(2)
    s.ticks(20)
    r.layout = single(0)
    r.labels = False
    r.say("Or let everybody be Bernard.\nUp to 32 players in a game.", YELLOW, y=70)
    import random
    rnd = random.Random(7)
    for step in range(8 * FPS):
        if step % 4 == 0:
            for _ in range(4):
                s.click_player(rnd.randrange(len(crowd)), rnd.randrange(10, 310), rnd.randrange(105, 135))
        s.ticks(1)
    backdrop = single(0)(r)
    s.close()

    r.hold(card([("MANIAC MANSION", PINK, 76), ("MULTIPLAYER", CYAN, 76)],
                ["github.com/janezkranjc/maniac-mansion-multiplayer", "",
                 "one Docker image  -  its own engine, in Rust", "bring your own copy of the game"], backdrop), 4.5)
    r.finish()


if __name__ == "__main__":
    main()
