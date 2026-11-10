"""Compares the OK button's focus ring corners, as rendered, against Jewel's intended geometry
computed analytically: a 2 dp stroke centred on the 4 dp rounded rect grown by 1.5 dp, at 2x.
Only pixels clearly outside the button itself are scored, so its fill and border don't mix in."""
import subprocess, sys, math
S = 2.0
BTN = (16*S, 16*S, 88*S, 44*S); BR = 4*S           # button rect and radius, device px
def rr_inside(x, y, l, t, r, b, rad):
    if x < l or x > r or y < t or y > b: return False
    cx = min(max(x, l + rad), r - rad); cy = min(max(y, t + rad), b - rad)
    return (x - cx) ** 2 + (y - cy) ** 2 <= rad * rad
def grow(d): l, t, r, b = BTN; return (l - d, t - d, r + d, b + d, BR + d)
OUT, INN = grow((1.5 + 1) * S), grow((1.5 - 1) * S)   # ring outer and inner edges
BLUE, WHITE = (0x35, 0x74, 0xF0), (255, 255, 255)
N = 16  # samples per pixel side for the reference; --samples changes it
def ideal(px, py):
    c = sum(1 for i in range(N) for j in range(N)
            if rr_inside(px + (i + .5) / N, py + (j + .5) / N, *OUT) and not rr_inside(px + (i + .5) / N, py + (j + .5) / N, *INN)) / (N * N)
    return tuple(round(w * (1 - c) + b * c) for w, b in zip(WHITE, BLUE)), c
def load(path):
    txt = subprocess.run(["magick", path, "-depth", "8", "txt:-"], capture_output=True, text=True).stdout.splitlines()[1:]
    px = {}
    for line in txt:
        xy, rest = line.split(":", 1)
        x, y = map(int, xy.split(","))
        nums = rest.split("(")[1].split(")")[0].split(",")
        px[(x, y)] = tuple(int(float(v)) for v in nums[:3])
    return px
def corners():
    l, t, r, b = BTN
    for (x0, y0) in [(l - 8, t - 8), (r - 10, t - 8), (l - 8, b - 10), (r - 10, b - 10)]:
        for y in range(int(y0), int(y0) + 18):
            for x in range(int(x0), int(x0) + 18):
                # skip the button and its own anti-aliased edge (centre within 1 px of it)
                if rr_inside(x + .5, y + .5, l - 1, t - 1, r + 1, b + 1, BR + 1): continue
                yield x, y
def coverage(rgb):
    """Ring coverage implied by a pixel, from its red channel (white 255 to blue 0x35)."""
    return (WHITE[0] - rgb[0]) / (WHITE[0] - BLUE[0])
def score(img):
    errs, bad, worst = [], 0, (0, None)
    global SIGNED; SIGNED = [0, 0]
    for x, y in corners():
        want, c = ideal(x, y)
        got = img[(x, y)]
        e = max(abs(a - b) for a, b in zip(want, got))
        errs.append(e)
        if e > 16:
            bad += 1
            SIGNED[0 if coverage(got) > c else 1] += 1
        if e > worst[0]: worst = (e, (x, y, round(c, 3), want, got))
    return sum(errs) / len(errs), bad, len(errs), worst
if __name__ == "__main__":
    # Usage: ring_ideal.py [--gate] PNG...  With --gate, exit 1 if any image has a corner pixel more
    # than 16/255 from the reference ring: the regression gate for the focus-ring finding.
    gate = "--gate" in sys.argv
    if "--samples" in sys.argv:
        N = int(sys.argv[sys.argv.index("--samples") + 1])
        del sys.argv[sys.argv.index("--samples"):sys.argv.index("--samples") + 2]
    failed = False
    for side in [a for a in sys.argv[1:] if a != "--gate"]:
        m, bad, n, worst = score(load(side))
        print(f"{side.split('/')[-2]:12s} {side.split('/')[-1]:30s} mean Δ {m:5.2f}  px Δ>16: {bad:3d}/{n}  worst {worst[0]}  (of those: {SIGNED[0]} extra ink, {SIGNED[1]} missing ink; reference {N}x{N} samples)")
        failed |= bad > 0
    if gate and failed:
        print("ring gate: FAILED")
        sys.exit(1)
