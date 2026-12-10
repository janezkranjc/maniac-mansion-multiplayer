#!/usr/bin/env python3
"""Dump and disassemble all scripts of a SCUMM v2 (enhanced) game with descumm.

Usage: dump_scripts.py <gamedir> <outdir> <path-to-descumm>
"""
import os
import struct
import subprocess
import sys


def load(gamedir, n):
    with open(os.path.join(gamedir, "%02d.LFL" % n), "rb") as f:
        return bytes(b ^ 0xFF for b in f.read())


def u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def descumm(tool, blob, tmp, extra=()):
    with open(tmp, "wb") as f:
        f.write(blob)
    r = subprocess.run([tool, "-2", *extra, tmp], capture_output=True)
    return r.stdout.decode("latin-1")


def main():
    gamedir, outdir, tool = sys.argv[1:4]
    os.makedirs(outdir, exist_ok=True)
    tmp = os.path.join(outdir, ".tmp.bin")
    idx = load(gamedir, 0)
    p = 2
    nobj = u16(idx, p)
    p += 2 + nobj

    def reslist(p, is_room=False):
        n = idx[p]
        p += 1
        rooms = list(idx[p:p + n])
        p += n
        offs = [u16(idx, p + 2 * i) for i in range(n)]
        p += 2 * n
        return p, list(zip(rooms, offs))

    p, rooms = reslist(p)
    p, costumes = reslist(p)
    p, scripts = reslist(p)
    p, sounds = reslist(p)

    files = {}

    def room(n):
        if n not in files:
            try:
                files[n] = load(gamedir, n)
            except FileNotFoundError:
                files[n] = None
        return files[n]

    for i, (rn, off) in enumerate(scripts):
        if off == 0xFFFF or rn == 0:
            continue
        data = room(rn)
        if data is None:
            continue
        size = u16(data, off)
        text = descumm(tool, data[off:off + size], tmp)
        with open(os.path.join(outdir, "script-%03d.txt" % i), "w") as f:
            f.write("; global script %d (room file %d)\n" % (i, rn))
            f.write(text)

    for rn in range(1, len(rooms)):
        data = room(rn)
        if data is None or len(data) < 30:
            continue
        size = u16(data, 0)
        excd = u16(data, 0x18)
        encd = u16(data, 0x1A)
        out = ["; room %d  width %d height %d" % (rn, u16(data, 4), u16(data, 6))]
        if excd:
            out.append("\n;;;; EXIT script")
            out.append(descumm(tool, data[excd - 4:encd or size], tmp, ("-u",)))
        if encd:
            out.append("\n;;;; ENTRY script")
            out.append(descumm(tool, data[encd - 4:size], tmp, ("-u",)))
        numobj = data[20]
        for i in range(numobj):
            obcd = u16(data, 28 + 2 * numobj + 2 * i)
            osize = u16(data, obcd)
            oid = u16(data, obcd + 4)
            nameoff = data[obcd + 14]
            name = ""
            if nameoff:
                q = obcd + nameoff
                while data[q]:
                    name += chr(data[q] & 0x7F)
                    q += 1
            out.append("\n;;;; OBJECT %d '%s' x=%d y=%d w=%d h=%d" % (
                oid, name, data[obcd + 7], data[obcd + 8] & 0x7F,
                data[obcd + 9], data[obcd + 13] >> 3))
            q = obcd + 15
            verbs = []
            while data[q]:
                verbs.append((data[q], data[q + 1]))
                q += 2
            for verb, voff in verbs:
                out.append(";; verb %d" % verb)
                out.append(descumm(tool, data[obcd + voff - 4:obcd + osize], tmp, ("-u",)))
        with open(os.path.join(outdir, "room-%02d.txt" % rn), "w") as f:
            f.write("\n".join(out))
    os.remove(tmp)


if __name__ == "__main__":
    main()
