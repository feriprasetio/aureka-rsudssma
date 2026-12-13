"""Generate public launcher artwork from the reviewed embedded logo; stdlib only."""
import argparse
import base64
import hashlib
import json
import os
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
PNG = b"\x89PNG\r\n\x1a\n"
SOURCE_SHA = "b6e33dd7195aa714ad0d6ab9948b6fe5ef5f96fa"


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def source_rows():
    match = re.search(r'data:image/png;base64,([A-Za-z0-9+/=]+)"', (ROOT / "logo-aureka-v2.svg").read_text())
    if not match:
        raise ValueError("Missing reviewed logo")
    data = base64.b64decode(match.group(1), validate=True)
    if hashlib.sha1(("blob " + str(len(data)) + "\0").encode() + data).hexdigest() != SOURCE_SHA:
        raise ValueError("Unreviewed logo artwork")
    if not data.startswith(PNG):
        raise ValueError("Invalid PNG")
    width, height, depth, color, compression, filtering, interlace = struct.unpack(">IIBBBBB", data[16:29])
    if (width, height, depth, color, compression, filtering, interlace) != (160, 136, 8, 6, 0, 0, 0):
        raise ValueError("Unexpected reviewed logo format")
    offset = 8
    compressed = bytearray()
    while offset < len(data):
        length = struct.unpack(">I", data[offset:offset + 4])[0]
        kind = data[offset + 4:offset + 8]
        if kind == b"IDAT":
            compressed.extend(data[offset + 8:offset + 8 + length])
        offset += 12 + length
    raw = zlib.decompress(compressed)
    stride = width * 4
    if len(raw) != (stride + 1) * height:
        raise ValueError("Unexpected PNG scanlines")
    rows = []
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        mode = raw[start]
        row = bytearray(raw[start + 1:start + 1 + stride])
        if mode > 4:
            raise ValueError("Invalid PNG filter")
        for x in range(stride):
            a = row[x - 4] if x >= 4 else 0
            b = previous[x]
            c = previous[x - 4] if x >= 4 else 0
            if mode == 1:
                predictor = a
            elif mode == 2:
                predictor = b
            elif mode == 3:
                predictor = (a + b) // 2
            elif mode == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                predictor = a if pa <= pb and pa <= pc else b if pb <= pc else c
            else:
                predictor = 0
            row[x] = (row[x] + predictor) & 255
        rows.append(row)
        previous = row
    return width, height, rows


def make_icon(size, source):
    width, height, rows = source
    # Square white canvas, original aspect ratio, no cropping.
    draw_width = size * 4 // 5
    draw_height = draw_width * height // width
    left, top = (size - draw_width) // 2, (size - draw_height) // 2
    pixels = bytearray()
    for y in range(size):
        pixels.append(0)
        for x in range(size):
            if left <= x < left + draw_width and top <= y < top + draw_height:
                sx = (x - left) * width // draw_width
                sy = (y - top) * height // draw_height
                r, g, b, a = rows[sy][sx * 4:sx * 4 + 4]
                pixels.extend((255 - ((255 - v) * a + 127) // 255 for v in (r, g, b)))
            else:
                pixels.extend((255, 255, 255))
    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    return PNG + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(pixels, 9)) + chunk(b"IEND", b"")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    target = args.verify or Path(os.environ["TRUNK_STAGING_DIR"])
    source = source_rows()
    manifest = json.loads((ROOT / "manifest.webmanifest").read_text())
    expected = [(192, "./icon-192.png"), (512, "./icon-512.png")]
    if [(i["sizes"], i["src"]) for i in manifest["icons"]] != [(f"{s}x{s}", p) for s, p in expected]:
        raise ValueError("Unexpected manifest icon contract")
    for size, path in expected:
        output = target / path
        payload = make_icon(size, source)
        if args.verify:
            if output.read_bytes() != payload:
                raise ValueError("Launcher icon differs from deterministic output")
        else:
            output.write_bytes(payload)


if __name__ == "__main__":
    main()
