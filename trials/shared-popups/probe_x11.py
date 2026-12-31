"""Runs the probe on a private X server (Xvfb and openbox) and prints what it said after each input.

usage: probe_x11.py APP OUT_DIR [CASE...]   (Linux; python3 with Pillow; Xvfb, openbox, xwininfo)
"""
import ctypes as C, os, re, subprocess, sys, time
from PIL import ImageGrab

APP, OUT, ONLY = sys.argv[1], sys.argv[2], sys.argv[3:]
os.makedirs(OUT, exist_ok=True)
D = ':' + os.environ.get('REPRO_DISPLAY', '88')
env = {k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'DISPLAY')} | {'DISPLAY': D}
procs = [subprocess.Popen(['Xvfb', D, '-screen', '0', '1000x700x24', '-nolisten', 'tcp'], stderr=subprocess.DEVNULL)]
time.sleep(1)
procs.append(subprocess.Popen(['openbox'], env=env, stderr=subprocess.DEVNULL))
time.sleep(1)
X, T = C.CDLL('libX11.so.6'), C.CDLL('libXtst.so.6')
X.XOpenDisplay.restype, X.XStringToKeysym.restype = C.c_void_p, C.c_ulong
dpy = C.c_void_p(X.XOpenDisplay(D.encode()))
def do(f, *a, wait=.15): f(dpy, *a); X.XSync(dpy, 0); time.sleep(wait)
def key(name):
    c = X.XKeysymToKeycode(dpy, C.c_ulong(X.XStringToKeysym(name.encode())))
    do(T.XTestFakeKeyEvent, c, 1, C.c_ulong(0), wait=.03); do(T.XTestFakeKeyEvent, c, 0, C.c_ulong(0), wait=.25)

class App:
    def __init__(self, name, **extra):
        print(f'\n=== {name}', flush=True)
        self.name, self.at, self.log = name, 0, f'{OUT}/{name}.log'
        self.p = subprocess.Popen([APP], env=env | extra, stdout=open(self.log, 'w'), stderr=open(self.log + '.err', 'w'))
        time.sleep(3)
        out = subprocess.run(['xwininfo', '-name', 'popup repro'], env=env, capture_output=True, text=True).stdout
        self.x, self.y = (int(re.search(f'Absolute upper-left {a}: *(-?\\d+)', out)[1]) for a in 'XY')
        self.said('start')
    def press(self, x, y): do(T.XTestFakeMotionEvent, -1, int(self.x + x), int(self.y + y), C.c_ulong(0)); do(T.XTestFakeButtonEvent, 1, 1, C.c_ulong(0), wait=.3)
    def release(self): do(T.XTestFakeButtonEvent, 1, 0, C.c_ulong(0), wait=.4)
    def said(self, what):
        time.sleep(.3)
        lines = open(self.log).read().splitlines(); new, self.at = lines[self.at:], len(lines)
        print(f'-- {what}\n   ' + '\n   '.join(new or ['(nothing)']), flush=True)
    def click(self, what, x, y): self.press(x, y); self.release(); self.said('click ' + what)
    def key(self, k): key(k); self.said('type ' + k)
    def shot(self, name): ImageGrab.grab(xdisplay=D).save(f'{OUT}/{self.name}-{name}.png')
    def end(self): print('-- exit before stop:', self.p.poll(), flush=True); self.p.terminate(); self.p.wait(5); time.sleep(.3)

GRAB, PLAIN, LATER, COUNT, FOCUS = (50, 25), (150, 25), (250, 25), (350, 25), (350, 65)
WFIELD, PFIELD, TOWINDOW, TOPOPUP = (60, 64), (100, 124), (80, 165), (190, 165)
def grab(a):
    a.click('Grab', *GRAB); a.key('a'); a.click('the field in the popup', *PFIELD); a.key('b'); a.shot('open')
    a.click('focus-window in the popup', *TOWINDOW); a.key('c')
def plain(a):
    a.click('the field in the window', *WFIELD); a.click('Plain', *PLAIN); a.key('a')
    a.click('the field in the popup', *PFIELD); a.key('b')
    a.click('focus-window in the popup', *TOWINDOW); a.key('c')
def later(a):
    a.click('the field in the window', *WFIELD); a.click('Later', *LATER); time.sleep(2); a.said('2 s later'); a.key('a')
    a.click('the field in the popup', *PFIELD); a.key('b')
def focus(a): a.click('Plain', *PLAIN); a.click('focus-popup in the window', *FOCUS); a.key('a')
def outside(a):
    a.click('Plain', *PLAIN); a.press(*COUNT); a.said('press on Count, held'); a.release(); a.said('release')
CASES = dict(grab=(grab, {}), plain=(plain, {}), later=(later, {}), focus=(focus, {'PROBE_KEEP': '1'}), outside=(outside, {}))
try:
    for name in ONLY or CASES:
        f, extra = CASES[name]; a = App(name, **extra)
        try: f(a)
        except Exception as e: print('SCRIPT ERROR', repr(e), flush=True)
        a.end()
finally:
    for p in reversed(procs): p.terminate()
