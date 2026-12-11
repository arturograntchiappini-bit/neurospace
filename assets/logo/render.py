"""Renders every file of the logo from the two ASCII grids (standard library only).

Run in this folder: python3 -I render.py
Grid characters: '.' transparent, '#' tile, 'o' mark.
"""
import struct
import zlib

COLOURS = {".": (0, 0, 0, 0), "#": (0x1A, 0x6A, 0xE0, 255), "o": (255, 255, 255, 255)}
FILLS = {"#": "#1a6ae0", "o": "#ffffff"}


def grid(name):
    return open(name).read().split()


def png(path, rows, scale):
    n = len(rows) * scale
    raw = bytearray()
    for row in rows:
        line = b"".join(bytes(COLOURS[c]) * scale for c in row)
        raw += (b"\0" + line) * scale

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    data = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    open(path, "wb").write(data)
    return data


def svg(path, rows, size):
    n = len(rows)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" width="{size}" height="{size}" shape-rendering="crispEdges">']
    for y, row in enumerate(rows):
        x = 0
        while x < n:
            end = x
            while end < n and row[end] == row[x]:
                end += 1
            if row[x] != ".":
                out.append(f'<rect x="{x}" y="{y}" width="{end - x}" height="1" fill="{FILLS[row[x]]}"/>')
            x = end
    out.append("</svg>")
    open(path, "w").write("\n".join(out))


def ico(path, images):
    out = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    offset = 6 + 16 * len(images)
    for size, data in images:
        out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    open(path, "wb").write(bytes(out) + b"".join(d for _, d in images))


big, small = grid("neurospace-32.txt"), grid("neurospace-16.txt")
svg("neurospace.svg", big, 1024)
svg("neurospace-16.svg", small, 512)
made = {}
for size in (16, 32, 48, 64, 128, 256, 512, 1024):
    rows = small if size in (16, 48) else big
    made[size] = png(f"neurospace-{size}.png", rows, size // len(rows))
ico("neurospace.ico", [(s, made[s]) for s in (16, 32, 48, 64, 128, 256)])
