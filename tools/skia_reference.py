#!/usr/bin/env python3
"""Rasterizes SVG files with Skia, as Jewel's SVG painter does, for Ruwel's rasterizer tests (#505).

Jewel draws an SVG icon with Skia's SVG module into a premultiplied N32 bitmap, on the CPU. This
script does the same with skia-python and writes each raster as a PNG whose bytes are the
premultiplied RGBA values (not straight alpha), so a test can compare them without rounding.

    python3 -m venv /tmp/skia && /tmp/skia/bin/pip install skia-python
    /tmp/skia/bin/python tools/skia_reference.py OUT_DIR PX FILE.svg [FILE.svg ...]

PX is the size of the longer side in pixels, as Ruwel's `icons::svg_rgba` takes it. Each output is
OUT_DIR/<name>@<PX>.png. On Linux, skia-python needs libEGL (apt-get install libegl1).
"""
import struct
import sys
import zlib
from pathlib import Path


def render(svg: bytes, px: int):
    import skia
    dom = skia.SVGDOM.MakeFromStream(skia.MemoryStream(svg))
    size = dom.containerSize()
    k = px / max(size.width(), size.height())
    w, h = round(size.width() * k), round(size.height() * k)
    surface = skia.Surface.MakeRaster(skia.ImageInfo.MakeN32Premul(w, h))
    canvas = surface.getCanvas()
    canvas.clear(0)
    canvas.scale(k, k)
    dom.render(canvas)
    pixels = surface.makeImageSnapshot().toarray(colorType=skia.kRGBA_8888_ColorType, alphaType=skia.kPremul_AlphaType)
    return w, h, pixels.tobytes()


def png(w: int, h: int, rgba: bytes) -> bytes:
    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    rows = b"".join(b"\0" + rgba[y * w * 4:(y + 1) * w * 4] for y in range(h))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    out, px = Path(sys.argv[1]), int(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[3:]:
        w, h, rgba = render(Path(name).read_bytes(), px)
        target = out / f"{Path(name).stem}@{px}.png"
        target.write_bytes(png(w, h, rgba))
        print(f"{target}: {w}x{h}")


if __name__ == "__main__":
    main()
