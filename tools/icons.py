#!/usr/bin/env python3
"""The app icons, stdlib only (make icons, in the build container).

pkg/icon.png (80x80) and pkg/largeIcon.png (130x130), the sizes appinfo.json wants. The webocu
apps' tile (the dark gradient in a box rounded at 0.22 of its side) with an amber disc: a light
sheen across it, the clamping ring and the hole in the middle.
"""
import math
import os
import struct
import sys
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BG_TOP = (16, 24, 40)
BG_BOTTOM = (8, 11, 18)
DISC_TOP = (255, 196, 64)
DISC_BOTTOM = (255, 122, 26)
SHEEN = (255, 240, 200)
RING = (10, 13, 19)
SS = 4  # supersampling for the edges


def in_box(px, py, n, r):
    cx = min(max(px, r), n - r)
    cy = min(max(py, r), n - r)
    return (px - cx) ** 2 + (py - cy) ** 2 <= r * r


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def colour(px, py, n):
    """The colour at a sample point, or None outside the tile."""
    if not in_box(px, py, n, n * 0.22):
        return None
    bg = mix(BG_TOP, BG_BOTTOM, py / n)
    cx, cy = n * 0.5, n * 0.5
    d = math.hypot(px - cx, py - cy) / n
    if d > 0.33 or d < 0.055:
        return bg
    c = mix(DISC_TOP, DISC_BOTTOM, (px + py) / (2 * n))
    # The sheen: a wedge of light from the top-left.
    a = math.degrees(math.atan2(py - cy, px - cx))
    if -165 <= a <= -115:
        c = mix(c, SHEEN, 0.45 * (1 - abs(a + 140) / 25))
    # The clamping ring round the hole.
    if 0.10 <= d <= 0.125:
        c = mix(c, RING, 0.55)
    return c


def draw(size):
    n = size * SS
    rows = []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            acc, cover = [0.0, 0.0, 0.0], 0
            for sy in range(SS):
                for sx in range(SS):
                    c = colour(x * SS + sx + 0.5, y * SS + sy + 0.5, n)
                    if c is not None:
                        cover += 1
                        for i in range(3):
                            acc[i] += c[i]
            if cover:
                row += bytes(int(round(acc[i] / cover)) for i in range(3))
                row.append(int(round(255 * cover / (SS * SS))))
            else:
                row += b"\0\0\0\0"
        rows.append(bytes(row))
    return rows


def png(size, rows):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\0" + r for r in rows)
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    for name, size in (("icon.png", 80), ("largeIcon.png", 130)):
        path = os.path.join(ROOT, "pkg", name)
        with open(path, "wb") as f:
            f.write(png(size, draw(size)))
        print(path, size)


if __name__ == "__main__":
    sys.exit(main())
