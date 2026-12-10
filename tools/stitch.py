#!/usr/bin/env python3
"""Stitch probe PNGs into a grid: stitch.py out.png cols a.png b.png ..."""
import struct
import sys
import zlib


def read(p):
    d = open(p, 'rb').read()
    pos = 8
    pal = b''
    idat = b''
    while pos < len(d):
        n, = struct.unpack('>I', d[pos:pos + 4])
        t = d[pos + 4:pos + 8]
        body = d[pos + 8:pos + 8 + n]
        pos += 12 + n
        if t == b'PLTE':
            pal = body
        if t == b'IDAT':
            idat += body
    raw = zlib.decompress(idat)
    return pal, [raw[y * 321 + 1:(y + 1) * 321] for y in range(200)]


def write(path, w, h, rows, pal):
    def chunk(t, dd):
        c = struct.pack(">I", len(dd)) + t + dd
        return c + struct.pack(">I", zlib.crc32(t + dd) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + r for r in rows)
    open(path, 'wb').write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 3, 0, 0, 0)) +
                           chunk(b"PLTE", pal) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


out, cols = sys.argv[1], int(sys.argv[2])
fr = [read(n) for n in sys.argv[3:]]
while len(fr) % cols:
    fr.append((fr[0][0], [bytes(320)] * 200))
rows = []
for r in range(0, len(fr), cols):
    for y in range(200):
        rows.append(b"".join(f[1][y] for f in fr[r:r + cols]))
write(out, 320 * cols, 200 * (len(fr) // cols), rows, fr[0][0])
