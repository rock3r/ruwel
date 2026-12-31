"""Prints what a screen reader finds of `examples/shared_popups.rs` while a menu and a popup with a text field are open (AT-SPI, X11).

usage: dbus-run-session -- python3 screen_reader.py APP [reach]      (Linux; Xvfb, openbox, AT-SPI and its Python bindings)

With `reach`, APP is `probe/src/bin/reach.rs`, a popup of plain Rune.
"""
import ctypes as C, os, subprocess, sys, tempfile, time
import gi
gi.require_version('Atspi', '2.0')

D, procs, failed = ':89', [], []
def spawn(argv, out=subprocess.DEVNULL): p = subprocess.Popen(argv, stdout=out, stderr=subprocess.DEVNULL); procs.append(p); return p
try:
    os.environ['DISPLAY'] = D; os.environ.pop('WAYLAND_DISPLAY', None)
    spawn(['Xvfb', D, '-screen', '0', '1000x700x24', '-nolisten', 'tcp']); time.sleep(1); spawn(['openbox']); time.sleep(1)
    for name in ('IsEnabled', 'ScreenReaderEnabled'):
        subprocess.run(['gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path', '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status', name, '<true>'], check=True, stdout=subprocess.DEVNULL)
    from gi.repository import Atspi
    Atspi.init()
    log = tempfile.TemporaryFile('w+'); app = spawn([sys.argv[1]], log); time.sleep(4)
    X, T = C.CDLL('libX11.so.6'), C.CDLL('libXtst.so.6'); X.XOpenDisplay.restype = C.c_void_p; X.XStringToKeysym.restype = C.c_ulong; d = C.c_void_p(X.XOpenDisplay(D.encode()))
    def do(f, *a): f(d, *a, C.c_ulong(0)); X.XSync(d, 0); time.sleep(.1)
    def key(name): c = X.XKeysymToKeycode(d, C.c_ulong(X.XStringToKeysym(name.encode()))); do(T.XTestFakeKeyEvent, c, 1); do(T.XTestFakeKeyEvent, c, 0); time.sleep(.5)
    def nodes(n, depth=0):
        if n is None: return
        yield depth, n
        for i in range(n.get_child_count()): yield from nodes(n.get_child_at_index(i), depth + 1)
    def tree():
        desk = Atspi.get_desktop(0); out = []
        for i in range(desk.get_child_count()):
            a = desk.get_child_at_index(i)
            if a is None or a.get_process_id() != app.pid: continue
            a.clear_cache()
            for depth, n in nodes(a):
                s = n.get_state_set(); out.append((depth, n.get_role_name(), n.get_name(), s.contains(Atspi.StateType.FOCUSED), s.contains(Atspi.StateType.SHOWING)))
        return out
    from PIL import ImageGrab
    im = ImageGrab.grab(xdisplay=D).convert('RGB'); px = im.load()
    wx, wy = next((x, y) for y in range(im.height) for x in range(im.width - 6) if all(px[x + i, y] == (255, 0, 255) for i in range(6)))
    def click(part):
        log.seek(0); r = [l.split()[2:] for l in log.read().splitlines() if l.startswith(f'RECT {part} ')][-1]; x, y, w, h = map(float, r)
        do(T.XTestFakeMotionEvent, -1, int(wx + x + w / 2), int(wy + y + h / 2)); do(T.XTestFakeButtonEvent, 1, 1); do(T.XTestFakeButtonEvent, 1, 0); time.sleep(1)
    def want(what, name, focused, count=1):
        t = tree(); hits = [n for n in t if n[2] == name and n[1] not in ('label', 'static', 'text leaf')]; ok = len(hits) == count and (not focused or hits[0][3])
        print('ok  ' if ok else 'FAIL', what, hits); ok or failed.append(what)
        if not ok: print(*['  ' * n[0] + repr(n[1:]) for n in t], sep='\n')
    if sys.argv[2:] == ['reach']:
        click('open'); click('focus'); want('the popup has the button once', 'in-popup', False); want('and it has the focus', 'in-popup', True)
    else:
        want('no menu yet', 'Copy', False, 0)
        click('menu'); key('Down'); key('Down'); want('the open menu has the item once', 'Copy', False); want('and it has the focus', 'Copy', True)
        key('Escape'); want('the menu is gone', 'Copy', False, 0); want('its button has the focus', 'Menu', True)
        click('find'); want('the popup has the button once', 'Go', False); want('and the field, next to the button that opened it', 'Find', False, 2)
    print(*['  ' * n[0] + repr(n[1:]) for n in tree()], sep='\n')
    print('FAILED' if failed else 'all as it has to be', *failed)
finally:
    for p in reversed(procs): p.terminate()
