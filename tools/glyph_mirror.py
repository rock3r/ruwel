"""Measures how far each radio glyph in a rasterEvidence capture differs from its own mirror image.

Usage: glyph_mirror.py radio_<api>.png radio_<api>.txt

For each glyph the .txt lists its intended origin. Compose may round the placement to whole device
pixels, so the script searches the mirror axis in half-pixel steps within 1.5 px of the intended
centre and reports the axis with the smallest difference. A symmetric glyph then scores near 0
wherever it landed. Top-bottom and left-right are measured separately: if only top-bottom is high,
the rasterised glyph itself is asymmetric. The score is the mean absolute difference per RGB
channel (0-255) over a 52 x 52 px window around the glyph."""
import subprocess, sys

def load(path):
    out = subprocess.run(["magick", path, "-depth", "8", "txt:-"], capture_output=True, text=True).stdout
    px = {}
    for line in out.splitlines()[1:]:
        xy, rest = line.split(":", 1)
        x, y = map(int, xy.split(","))
        px[(x, y)] = tuple(int(float(v)) for v in rest.split("(")[1].split(")")[0].split(",")[:3])
    return px

def mirror_score(px, x0, y0, n, axis2, vertical):
    """Mean |p - mirror(p)| over an n x n window at (x0, y0); axis2 is twice the axis position."""
    tot = cnt = 0
    for y in range(y0, y0 + n):
        for x in range(x0, x0 + n):
            mx, my = (x, axis2 - 1 - y) if vertical else (axis2 - 1 - x, y)
            a, b = px.get((x, y)), px.get((mx, my))
            if a is None or b is None: continue
            tot += sum(abs(i - j) for i, j in zip(a, b)); cnt += 3
    return tot / cnt

def best(px, x0, y0, size, vertical):
    c2 = round(2 * ((y0 if vertical else x0) + size / 2))
    win = (int(x0) - 2, int(y0) - 2, int(size) + 4)
    return min((mirror_score(px, *win, a, vertical), a / 2) for a in range(c2 - 3, c2 + 4))

if __name__ == "__main__":
    png, txt = sys.argv[1], sys.argv[2]
    px = load(png)
    print(f"{'asset':26s} {'renderer':8s} {'offset':>6s}  top-bottom (axis)   left-right (axis)")
    for line in open(txt).read().splitlines()[1:]:
        asset, renderer, off, origin, size = line.split()
        ox, oy = map(float, origin.split("=")[1].split(","))
        s = float(size.split("=")[1])
        tb, tba = best(px, ox, oy, s, True)
        lr, lra = best(px, ox, oy, s, False)
        print(f"{asset:26s} {renderer:8s} {off.split('=')[1]:>6s}  {tb:6.2f} ({tba:6.1f})    {lr:6.2f} ({lra:6.1f})")
