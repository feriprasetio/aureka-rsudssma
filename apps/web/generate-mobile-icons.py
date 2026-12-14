"""Generate public launcher artwork from the reviewed vector logo; stdlib only."""
import argparse
import json
import os
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
PNG = b"\x89PNG\r\n\x1a\n"


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def source_rows():
    """Rasterize the reviewed vector symbol using even-odd scanline fills."""
    import xml.etree.ElementTree as ET

    root = ET.parse(ROOT / "logo-aureka-v2.svg").getroot()
    width, height = 552, 544
    rows = [bytearray(width * 4) for _ in range(height)]
    ns = {"s": "http://www.w3.org/2000/svg"}
    for name, rgb in (("symbol-primary", (21, 132, 63)), ("symbol-accent", (255, 196, 0))):
        node = root.find(f".//s:path[@id='{name}']", ns)
        if node is None:
            raise ValueError("Missing vector symbol")
        polygons = []
        for part in node.attrib["d"].split("M")[1:]:
            points = [tuple(map(float, p.split(","))) for p in part.rstrip("Z").split("L")]
            polygons.append(points)
        pixel = bytes((*rgb, 255))
        for y, row in enumerate(rows):
            sy = (y + 0.5) / 2
            intersections = []
            for polygon in polygons:
                for (x1, y1), (x2, y2) in zip(polygon, polygon[1:] + polygon[:1]):
                    if (y1 <= sy < y2) or (y2 <= sy < y1):
                        intersections.append(x1 + (sy - y1) * (x2 - x1) / (y2 - y1))
            intersections.sort()
            for start, end in zip(intersections[::2], intersections[1::2]):
                left = max(0, int(start * 2 + 0.5))
                right = min(width, int(end * 2 + 0.5))
                row[left * 4:right * 4] = pixel * (right - left)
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


def favicon_assets():
    """Theme variants use the same source path geometry and reviewed palette."""
    import xml.etree.ElementTree as ET

    ns = {"s": "http://www.w3.org/2000/svg"}
    root = ET.parse(ROOT / "logo-aureka-v2.svg").getroot()
    primary = root.find(".//s:path[@id='symbol-primary']", ns).attrib["d"]
    accent = root.find(".//s:path[@id='symbol-accent']", ns).attrib["d"]
    palettes = {
        "alkadrie-light": ("#15843f", "#ffc400"),
        "alkadrie-dark": ("#4ade80", "#ffc400"),
        "minimalis-light": ("#18181b", "#71717a"),
        "minimalis-dark": ("#f4f4f5", "#a1a1aa"),
        "modern-light": ("#163c6b", "#3979c9"),
        "modern-dark": ("#93bbff", "#60a5fa"),
    }
    for key, (fg, secondary) in palettes.items():
        data = (
            '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 276 272">'
            f'<path fill="{fg}" fill-rule="evenodd" d="{primary}"/>'
            f'<path fill="{secondary}" fill-rule="evenodd" d="{accent}"/>'
            '</svg>\n'
        ).encode()
        yield f"favicon-{key}.svg", data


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
    for name, payload in favicon_assets():
        output = target / name
        if args.verify:
            if output.read_bytes() != payload:
                raise ValueError("Favicon differs from deterministic output")
        else:
            output.write_bytes(payload)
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
