"""Drives `examples/shared_popups.rs`, or `examples/dialog_windows.rs`, on a private desktop, and says for each step whether it did what it had to.

usage: shown.py x11 APP OUT_DIR          (Linux; python3 with Pillow; Xvfb, openbox)
       shown.sh APP OUT_DIR GTOUCH       (Linux; a headless GNOME Shell on a bus of its own; it starts this script)
       shown.py macos APP OUT_DIR DRIVER (shown_macos.swift, built with swiftc; needs the Accessibility and Screen Recording permissions)
       shown.py windows APP OUT_DIR      (in the session of the desktop)

macOS and Windows have no private desktop: it takes the pointer and the keyboard for two minutes. It presses and types only
when a window of the example is the target. Otherwise the step fails.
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
        # On a busy machine the click can open the calendar of the shell or its overview, which then cover the window.
        self.key('Escape'); self.send('overview off'); time.sleep(1)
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

class MacOS:
    def __init__(self): self.env = dict(os.environ)
    def start(self, p):
        self.p = subprocess.Popen([sys.argv[4], str(p.pid), OUT], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); procs.append(self.p)
        r = self.send('check')
        if r != 'ok': raise RuntimeError(r)
        self.send('front'); time.sleep(.5)
        r = self.send('window')
        if not r.startswith('ok'): raise RuntimeError(r)
        return [float(v) for v in r.split()[1:]]
    def stop(self): self.p.stdin.close(); self.p.wait()
    def send(self, line):
        self.p.stdin.write(line + '\n'); self.p.stdin.flush(); r = self.p.stdout.readline().strip()
        if not r.startswith('ok'): print('driver:', line, r, flush=True)
        time.sleep(.06); return r
    def move(self, x, y): self.send(f'point {x} {y}')
    def button(self, b, down): self.send(f'button {b} {int(down)}')
    def key(self, name): self.send(f'key {name}')
    def colours(self, x, y, w, h, name): r = self.send(f'colours {x} {y} {w} {h} {name}').split(); return int(r[1]) if r[0] == 'ok' else 0

class Windows:
    KEYS = dict(Down=0x28, Up=0x26, Left=0x25, Right=0x27, Return=0x0d, Escape=0x1b, End=0x23, Tab=0x09, h=0x48, i=0x49, space=0x20)
    def __init__(self):
        from ctypes import wintypes as W
        self.env, self.W, self.u, self.g = dict(os.environ), W, C.windll.user32, C.windll.gdi32
        self.u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
        for f in (self.u.WindowFromPoint, self.u.GetForegroundWindow, self.u.GetDC, self.g.CreateCompatibleDC, self.g.CreateCompatibleBitmap): f.restype = C.c_void_p
        self.u.WindowFromPoint.argtypes = [W.POINT]
    def owner(self, h): o = self.W.DWORD(); self.u.GetWindowThreadProcessId(C.c_void_p(h), C.byref(o)); return o.value
    def start(self, p):
        self.pid, found = p.pid, []
        @C.WINFUNCTYPE(C.c_bool, C.c_void_p, C.c_void_p)
        def each(h, _):
            if self.owner(h) == self.pid and self.u.IsWindowVisible(C.c_void_p(h)) and self.u.GetWindowTextLengthW(C.c_void_p(h)): found.append(h)
            return True
        self.u.EnumWindows(each, None); h = C.c_void_p(found[0])
        for order in (-1, -2): self.u.SetWindowPos(h, C.c_void_p(order), 200, 200, 0, 0, 0x11)  # over the other windows, but not for good
        time.sleep(.5); self.scale = self.u.GetDpiForWindow(h) / 96; o = self.W.POINT(); self.u.ClientToScreen(h, C.byref(o)); print('scale', self.scale)
        return o.x / self.scale, o.y / self.scale
    def stop(self): pass
    def px(self, v): return round(v * self.scale)
    def move(self, x, y): self.pos = self.W.POINT(self.px(x), self.px(y)); self.u.SetCursorPos(self.pos.x, self.pos.y); self.u.mouse_event(1, 0, 0, 0, 0); time.sleep(.06)
    def button(self, b, down):
        if down and self.owner(self.u.WindowFromPoint(self.pos)) != self.pid: print('refused: another window is there', flush=True); return
        self.u.mouse_event({1: (4, 2), 3: (16, 8)}[b][int(down)], 0, 0, 0, 0); time.sleep(.06)
    def key(self, name):
        if self.owner(self.u.GetForegroundWindow()) != self.pid: print('refused: another app has the keyboard', flush=True); return
        k = self.KEYS[name]; ext = 1 if 0x23 <= k <= 0x28 else 0
        for up in (0, 2): self.u.keybd_event(k, self.u.MapVirtualKeyW(k, 0), ext | up, 0); time.sleep(.03)
    def colours(self, x, y, w, h, name):
        x, y, w, h = map(self.px, (x, y, w, h))
        if self.owner(self.u.WindowFromPoint(self.W.POINT(x + w // 2, y + h // 2))) != self.pid: print('refused: another window is there', flush=True); return 0
        import struct
        dc = C.c_void_p(self.u.GetDC(None)); m = C.c_void_p(self.g.CreateCompatibleDC(dc)); b = C.c_void_p(self.g.CreateCompatibleBitmap(dc, w, h)); self.g.SelectObject(m, b)
        self.g.BitBlt(m, 0, 0, w, h, dc, x, y, 0x00CC0020); head = struct.pack('<IiiHHIIiiII', 40, w, -h, 1, 32, 0, w * h * 4, 0, 0, 0, 0); d = C.create_string_buffer(w * h * 4)
        self.g.GetDIBits(m, b, 0, h, d, head, 0); self.g.DeleteDC(m); self.g.DeleteObject(b); self.u.ReleaseDC(None, dc)
        open(f'{OUT}/{name}.bmp', 'wb').write(struct.pack('<2sIHHI', b'BM', 54 + len(d.raw), 0, 0, 54) + head + d.raw)
        return len({d.raw[i:i + 3] for i in range(0, w * h * 4, 4)})

class Run:
    def __init__(self, desk, name):
        self.desk, self.name = desk, name
        self.p = spawn([APP], desk.env, name); time.sleep(3 if KIND == 'x11' else 6)  # GNOME moves a new window in
        if hasattr(desk, 'start'): self.x, self.y = desk.start(self.p); self.click('corner'); time.sleep(.5); return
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
        time.sleep(.3); x, y, rw, rh = self.rect(k); x, y = int(self.x + x), int(self.y + y); name = what.replace(' ', '-')
        if hasattr(self.desk, 'colours'): seen = self.desk.colours(x, y, rw, rh, f'{self.name}-{name}')
        else:
            w, h, d, st, n = self.shot(name)
            seen = len({bytes(d[j * st + i * n:j * st + i * n + 3]) for j in range(max(y, 0), min(int(y + rh), h)) for i in range(max(x, 0), min(int(x + rw), w))})
        ok = seen > 8; print(('ok   ' if ok else 'FAIL ') + f'{what}: {k} is on the screen ({seen} colours)', flush=True)
        if not ok: failed.append(f'{self.name}: {what} is not on the screen')
    def shot(self, n): return hasattr(self.desk, 'shot') and self.desk.shot(f'{OUT}/{self.name}-{n}.png')
    def end(self):
        if hasattr(self.desk, 'stop'): self.desk.stop()
        print('     still running:', self.p.poll() is None, flush=True); self.p.terminate(); time.sleep(.5); print('    ', open(f'{OUT}/{self.name}.err').read()[:600])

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
def dialog(a):
    a.click('open'); a.want('a click opens the dialog', 'open=true', r'focus=Some\("ok"\)'); a.drawn('the dialog', 'ok')
    a.click('behind'); a.want('a click behind it does nothing', 'open=true', 'behind=0')
    a.click('name'); a.key('h', 'i'); a.want('the keyboard types in its field', 'name="hi"', 'back=""')
    a.click('list'); a.want('its list opens', 'list=true', 'open=true'); a.drawn('its list', 'list_popup_1')
    a.key('Down', 'Return'); a.want('the keyboard picks in the list', 'list=false/1', 'open=true')
    a.click('menu'); a.want('its menu opens', 'menu=true', 'open=true'); a.click('second'); a.want('a click picks in the menu', 'menu=false', r'picked=\["second"\]', 'open=true')
    a.click('area', 3); a.want('a secondary click opens a context menu', 'context=true', 'open=true'); a.drawn('its context menu', 'here')
    (ax, ay), (hx, hy) = a.at('area'), a.at('here'); near = abs(hx - ax) < 80 and abs(hy - ay) < 40
    print(('ok   ' if near else 'FAIL ') + 'the context menu is at the pointer', (hx - ax, hy - ay), flush=True)
    if not near: failed.append(f'{a.name}: the context menu is not at the pointer')
    a.click('here'); a.want('a click picks in it', 'context=false', r'picked=\["second", "here"\]', 'open=true')
    a.click('list'); a.want('its list opens again', 'list=true'); a.click('name'); a.want('a click elsewhere in the dialog closes the list', 'list=false', 'open=true')
    a.click('menu'); a.want('its menu opens again', 'menu=true'); a.click('name'); a.want('a click elsewhere in the dialog closes the menu', 'menu=false', 'open=true')
    a.click('area', 3); a.want('its context menu opens again', 'context=true'); a.click('name'); a.want('a click elsewhere in the dialog closes the context menu', 'context=false', 'open=true')
    a.move('tipped'); time.sleep(1.5); a.want('the pointer shows its tooltip', 'tip=true'); a.drawn('its tooltip', 'tip')
    a.key('Escape'); a.want('Escape closes it', 'open=false', r'focus=Some\("open"\)')
    a.click('behind'); a.want('the window takes clicks again', 'behind=1')
def over(a):
    a.click('open'); a.click('more'); a.want('a dialog opens over the dialog', 'open=true over=true', r'focus=Some\("done"\)'); a.drawn('the dialog over it', 'done')
    a.click('name'); a.key('h'); a.want('the lower one takes no input', 'over=true', 'name=""', r'focus=Some\("done"\)')
    a.click('behind'); a.want('the window takes none either', 'over=true', 'behind=0')
    a.key('Escape'); a.want('Escape closes the upper one only', 'open=true over=false', r'focus=Some\("more"\)')
    a.click('name'); a.key('h'); a.want('the lower one takes input again', 'name="h"')
    a.key('Return'); a.want('Enter presses its default button', 'open=false', r'focus=Some\("open"\)')
def inactive(a):
    a.click('menu'); a.want('a click opens the menu', 'menu=true')
    other = spawn([APP], a.desk.env, 'other'); time.sleep(4); a.want('another window gets the focus, and the menu goes', 'menu=false'); other.terminate(); time.sleep(.5)
def find(a):
    a.click('find'); a.want('a click opens a popup with a text field', 'find=true'); a.drawn('the popup', 'go')
    a.key('h', 'i'); a.want('the keyboard types in it', 'query="hi"'); a.shot('typed')
    a.key('Tab', 'space'); a.want('Tab and Space press its button', r'picked=\["go"\]', r'focus=Some\("go"\)')
    a.click('query'); a.key('i'); a.want('a click puts the caret in the field', 'query="hii"')
    a.key('Escape'); a.want('Escape closes it', 'find=false', r'focus=Some\("find"\)')
    a.key('h'); a.want('the window has the keys again', 'query="hii"')
try:
    desk = {'x11': X11, 'gnome': Gnome, 'macos': MacOS, 'windows': Windows}[KIND]()
    steps = (dialog, over) if 'dialog' in os.path.basename(APP) else (tooltip, combo, menu, submenu, context, find) + ((inactive,) if KIND in ('x11', 'gnome') else ())
    for f in steps:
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
