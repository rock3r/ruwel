"""Prints what a screen reader finds of `examples/shared_popups.rs` while a menu and a popup with a text field are open, or of `examples/dialog_windows.rs`
while a dialog is open, when APP's name contains "dialog" (AT-SPI, X11).

usage: dbus-run-session -- python3 screen_reader.py APP      (Linux; Xvfb, openbox, AT-SPI and its Python bindings)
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
    def want(what, name, focused, count=1, role=None):
        t = tree(); hits = [n for n in t if n[2] == name and (n[1] == role if role else n[1] not in ('label', 'static', 'text leaf'))]; ok = len(hits) == count and (not focused or hits[0][3])
        print('ok  ' if ok else 'FAIL', what, hits); ok or failed.append(what)
        if not ok: print(*['  ' * n[0] + repr(n[1:]) for n in t], sep='\n')
    if 'dialog' in os.path.basename(sys.argv[1]):
        want('the window has its button', 'Behind', False, 2); want('no dialog yet', 'A dialog', False, 0, 'dialog')
        click('open'); want('the dialog is there once', 'A dialog', False, 1, 'dialog')
        want('the window behind it is not read', 'Behind', False, 0)
        print(*['  ' * n[0] + repr(n[1:]) for n in tree()], sep='\n')
        want('its button has the focus', 'OK', True)
        click('menu'); key('Down'); want('the item of its menu has the focus', 'first', True)
        key('Escape'); want('the menu is gone', 'first', False, 0); want('the dialog stays when its menu closes', 'A dialog', False, 1, 'dialog')
        key('Escape'); want('the dialog is gone', 'A dialog', False, 0, 'dialog'); want('the window is read again', 'Behind', False, 2); want('and its button has the focus', 'Open', True)
    else:
        want('no menu yet', 'Copy', False, 0)
        click('menu'); key('Down'); key('Down'); want('the open menu has the item once', 'Copy', False); want('and it has the focus', 'Copy', True)
        key('Escape'); want('the menu is gone', 'Copy', False, 0); want('its button has the focus', 'Menu', True)
        click('find'); want('the popup has the button once', 'Go', False); want('and the field, next to the button that opened it', 'Find', False, 2)
    print(*['  ' * n[0] + repr(n[1:]) for n in tree()], sep='\n')
    print('FAILED' if failed else 'all as it has to be', *failed)
finally:
    for p in reversed(procs): p.terminate()
