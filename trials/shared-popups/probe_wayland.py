"""Runs the probe on a private headless GNOME Shell and prints what it said after each input.

usage: probe_wayland.sh APP OUT_DIR GTOUCH [CASE...]   (it starts this script on a session bus)
"""
import os, subprocess, sys, time
import gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf

APP, OUT, GTOUCH, ONLY = *sys.argv[1:4], sys.argv[4:]
env = {k: v for k, v in os.environ.items() if k not in ('DISPLAY', 'WAYLAND_DISPLAY')}
procs = []
def spawn(argv, name, env=env):
    p = subprocess.Popen(argv, stdout=open(f'{OUT}/{name}', 'w'), stderr=open(f'{OUT}/{name}.err', 'w'), env=env); procs.append(p); return p
spawn(['pipewire'], 'pipewire'); spawn(['wireplumber'], 'wireplumber'); time.sleep(1)
spawn(['gnome-shell', '--headless', '--unsafe-mode', '--wayland', '--no-x11', '--virtual-monitor', '1000x700', '--wayland-display', 'wayland-probe'], 'gnome-shell')
for _ in range(80):
    if os.path.exists(os.environ['XDG_RUNTIME_DIR'] + '/wayland-probe'): break
    time.sleep(.25)
time.sleep(3)
drv = subprocess.Popen([sys.executable, GTOUCH], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env); procs.append(drv)
drv.stdout.readline()
def send(*lines):
    for l in lines:
        drv.stdin.write(l + '\n'); drv.stdin.flush(); r = drv.stdout.readline().strip()
        if not r.startswith(('ok', 'overview')): print('driver:', r, flush=True)
# The fill of the window, oklch(0.25, 0.02, 255).
WINDOW = (27, 34, 43)

class App:
    def __init__(self, name, **extra):
        print(f'\n=== {name}', flush=True)
        self.name, self.at, self.log = name, 0, f'{OUT}/{name}.log'
        self.p = spawn([APP], name + '.log', dict(env, WAYLAND_DISPLAY='wayland-probe', **extra)); time.sleep(3)
        send('overview off'); time.sleep(2); self.x, self.y = self.find(); self.click('an empty place', 200, 230)
    def find(self):
        img = self.shot('start'); d, st, n = img.get_pixels(), img.get_rowstride(), img.get_n_channels()
        for y in range(img.get_height()):
            run = 0
            for x in range(img.get_width()):
                i = y * st + x * n
                run = run + 1 if all(abs(d[i + k] - WINDOW[k]) <= 3 for k in range(3)) else 0
                if run == 40: return x - 39, y
        raise RuntimeError('no window')
    def shot(self, name): path = f'{OUT}/{self.name}-{name}.png'; send('shot ' + path); return GdkPixbuf.Pixbuf.new_from_file(path)
    def said(self, what):
        time.sleep(.5)
        lines = open(self.log).read().splitlines(); new, self.at = lines[self.at:], len(lines)
        print(f'-- {what}\n   ' + '\n   '.join(new or ['(nothing)']), flush=True)
    def click(self, what, x, y): send(f'point {self.x + x} {self.y + y}', 'sleep 100', f'click {self.x + x} {self.y + y}', 'sleep 300'); self.said('click ' + what)
    def key(self, k): send(f'key {ord(k)}', 'sleep 150'); self.said('type ' + k)
    def end(self): print('-- exit before stop:', self.p.poll(), flush=True); self.p.terminate(); time.sleep(.5)

GRAB, PLAIN, LATER, FOCUS = (50, 25), (150, 25), (250, 25), (350, 65)
# Rune counts a popup's place from the top of the title bar that it draws, 36 points above the content.
WFIELD, PFIELD, TOWINDOW = (60, 64), (100, 88), (80, 129)
def grab(a):
    a.click('Grab', *GRAB); a.shot('open'); a.key('a'); a.click('the field in the popup', *PFIELD); a.key('b'); a.click('focus-window in the popup', *TOWINDOW); a.key('c')
def focused_grab(a): a.click('the field in the window', *WFIELD); a.click('Grab', *GRAB); a.key('a'); a.shot('open')
def plain(a):
    a.click('the field in the window', *WFIELD); a.click('Plain', *PLAIN); a.key('a'); a.click('the field in the popup', *PFIELD); a.key('b')
    a.click('focus-window in the popup', *TOWINDOW); a.key('c')
def later(a):
    a.click('the field in the window', *WFIELD); a.click('Later', *LATER); time.sleep(2); a.said('2 s later'); a.key('a'); a.click('the field in the popup', *PFIELD); a.key('b')
def focus(a): a.click('Plain', *PLAIN); a.click('focus-popup in the window', *FOCUS); a.key('a')
CASES = dict(grab=(grab, {}), focused_grab=(focused_grab, {}), plain=(plain, {}), later=(later, {}), focus=(focus, {'PROBE_KEEP': '1'}))
try:
    # The first app in a new session doesn't get the first clicks, so start with one that doesn't count.
    a = App('warm'); a.end()
    for name in ONLY or CASES:
        f, extra = CASES[name]
        try: a = App(name, **extra); f(a)
        except Exception as e: print('SCRIPT ERROR', repr(e), flush=True)
        a.end()
finally:
    for p in reversed(procs): p.terminate()
    time.sleep(1)
    for p in procs:
        if p.poll() is None: p.kill()
