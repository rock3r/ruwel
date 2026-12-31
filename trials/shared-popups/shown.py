"""Drives `examples/shared_popups.rs` on a private desktop, and says for each step whether it did what it had to.

usage: shown.py x11 APP OUT_DIR          (Linux; python3 with Pillow; Xvfb, openbox)
       shown.sh APP OUT_DIR GTOUCH       (Linux; a headless GNOME Shell on a bus of its own; it starts this script)
"""
import ctypes as C, os, re, subprocess, sys, time

KIND, APP, OUT = sys.argv[1:4]
os.makedirs(OUT, exist_ok=True)
base = {k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'DISPLAY')}
procs, failed = [], []
def spawn(argv, env, name): p = subprocess.Popen(argv, env=env, stdout=open(f'{OUT}/{name}.log', 'w'), stderr=open(f'{OUT}/{name}.err', 'w')); procs.append(p); return p

class X11:
    def __init__(self):
        D = ':89'; self.env = base | {'DISPLAY': D}
        spawn(['Xvfb', D, '-screen', '0', '1000x700x24', '-nolisten', 'tcp'], base, 'xvfb'); time.sleep(1)
        spawn(['openbox'], self.env, 'openbox'); time.sleep(1)
        self.X, self.T = C.CDLL('libX11.so.6'), C.CDLL('libXtst.so.6')
        self.X.XOpenDisplay.restype, self.X.XStringToKeysym.restype = C.c_void_p, C.c_ulong
        self.d, self.D = C.c_void_p(self.X.XOpenDisplay(D.encode())), D
    def do(self, f, *a): f(self.d, *a, C.c_ulong(0)); self.X.XSync(self.d, 0); time.sleep(.06)
    def move(self, x, y): self.do(self.T.XTestFakeMotionEvent, -1, int(x), int(y))
    def button(self, b, down): self.do(self.T.XTestFakeButtonEvent, b, int(down))
    def key(self, name):
        c = self.X.XKeysymToKeycode(self.d, C.c_ulong(self.X.XStringToKeysym(name.encode())))
        self.do(self.T.XTestFakeKeyEvent, c, 1); self.do(self.T.XTestFakeKeyEvent, c, 0)
    def shot(self, path):
        from PIL import ImageGrab
        i = ImageGrab.grab(xdisplay=self.D).convert('RGB'); i.save(path); return i.width, i.height, i.tobytes(), i.width * 3, 3

class Gnome:
    KEYS = dict(Down=0xff54, Up=0xff52, Left=0xff51, Right=0xff53, Return=0xff0d, Escape=0xff1b, End=0xff57, Tab=0xff09, h=0x68, i=0x69, space=0x20)
    def __init__(self):
        self.env = base | {'WAYLAND_DISPLAY': 'wayland-shown'}
        spawn(['pipewire'], base, 'pipewire'); spawn(['wireplumber'], base, 'wireplumber'); time.sleep(1)
        spawn(['gnome-shell', '--headless', '--unsafe-mode', '--wayland', '--no-x11', '--virtual-monitor', '1000x700', '--wayland-display', 'wayland-shown'], base, 'gnome-shell')
        for _ in range(80):
            if os.path.exists(os.environ['XDG_RUNTIME_DIR'] + '/wayland-shown'): break
            time.sleep(.25)
        time.sleep(3)
        self.p = subprocess.Popen([sys.executable, sys.argv[4]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=base); procs.append(self.p)
        self.p.stdout.readline()
        warm = spawn([APP], self.env, 'warm'); time.sleep(3); self.send('overview off'); time.sleep(1); self.move(500, 350); self.button(1, 1); self.button(1, 0); self.key('Up'); warm.terminate(); time.sleep(1)
    def send(self, line):
        self.p.stdin.write(line + '\n'); self.p.stdin.flush(); r = self.p.stdout.readline().strip()
        if not r.startswith(('ok', 'overview')): print('driver:', r)
        time.sleep(.06)
    def move(self, x, y): self.send(f'point {x} {y}')
    def button(self, b, down): self.send(f'button {b} {int(down)}')
    def key(self, name): self.send(f'key {self.KEYS[name]}')
    def shot(self, path):
        import gi; gi.require_version('GdkPixbuf', '2.0'); from gi.repository import GdkPixbuf
        self.send('shot ' + path); i = GdkPixbuf.Pixbuf.new_from_file(path)
        return i.get_width(), i.get_height(), i.get_pixels(), i.get_rowstride(), i.get_n_channels()

class Run:
    def __init__(self, desk, name):
        self.desk, self.name = desk, name
        self.p = spawn([APP], desk.env, name); time.sleep(3 if KIND == 'x11' else 6)  # GNOME moves a new window in
        w, h, d, st, n = desk.shot(f'{OUT}/{name}-start.png')
        x, y = next((x, y) for y in range(h) for x in range(w - 6) if all(d[y * st + (x + i) * n] > 240 and d[y * st + (x + i) * n + 1] < 20 and d[y * st + (x + i) * n + 2] > 240 for i in range(6)))
        c = self.rect('corner'); self.x, self.y = x - c[0], y - c[1]
        print(f'== {name}: corner of the window at {self.x} {self.y}', flush=True)
        self.click('corner'); time.sleep(.5)  # the window gets the focus
    def lines(self, kind): return [l for l in open(f'{OUT}/{self.name}.log').read().splitlines() if l.startswith(kind)]
    def rect(self, k): return [float(v) for v in self.lines(f'RECT {k} ')[-1].split()[2:]]
    def state(self): return self.lines('STATE')[-1]
    def at(self, k): r = self.rect(k); return self.x + r[0] + r[2] / 2, self.y + r[1] + r[3] / 2
    def move(self, k): x, y = self.at(k); self.desk.move(x - 3, y); self.desk.move(x, y); time.sleep(.4)
    def press(self, b=1): self.desk.button(b, 1); time.sleep(.3)
    def release(self, b=1): self.desk.button(b, 0); time.sleep(.4)
    def click(self, k, b=1): self.move(k); self.press(b); self.release(b)
    def key(self, *names):
        for n in names: self.desk.key(n); time.sleep(.3)
    def want(self, what, *parts):
        s = self.state(); ok = all(re.search(p, s) for p in parts); print(('ok   ' if ok else 'FAIL ') + what + ('' if ok else f'\n     wanted {parts}\n     {s}'), flush=True)
        if not ok: failed.append(f'{self.name}: {what}')
    def drawn(self, what, k):
        """Whether the part `k` has something of its own on the screen: more than one colour, and not the window's or the desktop's alone."""
        time.sleep(.3); w, h, d, st, n = self.shot(what.replace(' ', '-')); x, y, rw, rh = self.rect(k); x, y = int(self.x + x), int(self.y + y)
        seen = {bytes(d[j * st + i * n:j * st + i * n + 3]) for j in range(max(y, 0), min(int(y + rh), h)) for i in range(max(x, 0), min(int(x + rw), w))}
        ok = len(seen) > 8; print(('ok   ' if ok else 'FAIL ') + f'{what}: {k} is on the screen ({len(seen)} colours)', flush=True)
        if not ok: failed.append(f'{self.name}: {what} is not on the screen')
    def shot(self, n): return self.desk.shot(f'{OUT}/{self.name}-{n}.png')
    def end(self): print('     still running:', self.p.poll() is None, flush=True); self.p.terminate(); time.sleep(.5); print('    ', open(f'{OUT}/{self.name}.err').read()[:600])

def tooltip(a):
    a.move('tipped'); time.sleep(1.5); a.want('the pointer shows the tooltip', 'tip=true'); a.drawn('the tooltip', 'tip')
    a.move('area'); a.want('the pointer leaves, and it goes', 'tip=false'); a.shot('gone')
def combo(a):
    a.click('city'); a.want('a click opens the list', 'city=true/0', r'focus=Some\("city"\)'); a.drawn('the list', 'city_popup_2')
    a.key('Down'); a.want('Down in the open list', 'city=true/1')
    a.key('End'); a.want('End in the open list', 'city=true/15'); a.drawn('the end of the list', 'city_popup_15')
    a.key('Return'); a.want('Enter closes it', 'city=false/15')
    a.click('city'); a.move('city_popup_2'); a.shot('hover'); a.press(); a.release(); a.want('a click on an item', 'city=false/')
    a.click('city'); a.click('area'); a.want('a click elsewhere closes it', 'city=false/')
def menu(a):
    a.click('menu'); a.want('a click opens the menu', 'menu=true'); a.drawn('the menu', 'copy')
    a.key('Down'); a.want('Down', r'focus=Some\("cut"\)'); a.move('copy'); a.want('the pointer moves the focus', r'focus=Some\("copy"\)'); a.shot('hover')
    a.key('Down'); a.want('Down goes on from there', r'focus=Some\("more"\)'); a.key('Up', 'Return'); a.want('Enter picks', 'menu=false', r'picked=\["copy"\]', r'focus=Some\("menu"\)')
    a.click('menu'); a.click('paste'); a.want('a click picks', 'menu=false', r'picked=\["copy", "paste"\]')
    a.click('menu'); a.key('Escape'); a.want('Escape closes it', 'menu=false', r'focus=Some\("menu"\)')
    a.click('menu'); a.move('city'); a.press(); a.want('a press outside reaches the window, and the menu stays', 'menu=true', 'city=true'); a.release(); a.want('it goes after the release', 'menu=false', 'city=true'); a.shot('gone')
def submenu(a):
    a.click('menu'); a.move('more'); a.want('the pointer opens the submenu', r'path: \[(UiKey\()?"more"'); a.drawn('the submenu', 'one')
    a.key('Down'); a.want('Down goes into it', r'focus=Some\("one"\)'); a.key('Left'); a.want('Left closes it', r'path: \[\]', r'focus=Some\("more"\)')
    a.key('Right'); a.click('two'); a.want('a click in it picks', 'menu=false', r'picked=\["two"\]')
def context(a):
    a.click('area', 3); a.want('a secondary click opens it', 'context=true'); a.drawn('the context menu', 'copy')
    a.key('Down', 'Return'); a.want('Down and Enter pick', 'context=false', r'picked=\["cut"\]')
    a.click('area', 3); a.click('tipped'); a.want('a click outside closes it', 'context=false')
def find(a):
    a.click('find'); a.want('a click opens a popup with a text field', 'find=true'); a.drawn('the popup', 'go')
    a.key('h', 'i'); a.want('the keyboard types in it', 'query="hi"'); a.shot('typed')
    a.key('Tab', 'space'); a.want('Tab and Space press its button', r'picked=\["go"\]', r'focus=Some\("go"\)')
    a.click('query'); a.key('i'); a.want('a click puts the caret in the field', 'query="hii"')
    a.key('Escape'); a.want('Escape closes it', 'find=false', r'focus=Some\("find"\)')
    a.key('h'); a.want('the window has the keys again', 'query="hii"')
try:
    desk = {'x11': X11, 'gnome': Gnome}[KIND]()
    for f in (tooltip, combo, menu, submenu, context, find):
        a = None
        try: a = Run(desk, f.__name__); f(a)
        except Exception as e: print('SCRIPT ERROR', repr(e), flush=True); failed.append(f.__name__)
        if a: a.end()
    print('FAILED:' if failed else 'all steps did what they had to', *failed, sep='\n')
finally:
    for p in reversed(procs): p.terminate()
    time.sleep(1)
    for p in procs:
        if p.poll() is None: p.kill()
