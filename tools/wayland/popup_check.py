"""Checks a native popup with loops in it, and the text typed into it, on a private headless GNOME
Shell (#927).

Run it through run_popup_check.sh, which gives it its own session bus and XDG_RUNTIME_DIR. It
starts its own PipeWire and WirePlumber, GNOME Shell with an 800x600 virtual monitor, the virtual
keyboard and pointer (gtouch.py) and the popup_check example, whose dialog has a text field. Then it checks:

1. The app lives while the caret blinks in the dialog and a text is typed into it letter by letter.
2. The caret blinks, and the squares in the dialog and in the window behind it pulse.
3. With a second popup open over the dialog, its square pulses, the caret still blinks and the field
   still takes keys, and the app lives when that popup closes.
4. The title, the label and the typed text look the same as in the dialog opened again, whose
   surface draws all its letters at once.
5. After another app's window had the keyboard, a click on the dialog gives it back to the field,
   also when the pointer already rested on the dialog.
6. The app quits with both popups open, without an error from the compositor.

It does all that twice: as an app runs, and with RUNE_WHOLE_FRAMES=1, with which Rune draws each
frame whole. A fault that ends the app in the first run then doesn't hide lost letters.
It prints PASS or FAIL for each and exits 1 when one fails. Logs and screenshots go to --logs.
"""
import argparse
import os
import subprocess
import sys
import time

import gi

gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
TYPED = 'Dogs pack boxes'
# Another app: a small window, which GNOME puts over the middle of the dialog.
OTHER = '''
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk
def show(app):
    window = Gtk.ApplicationWindow(application=app, title="Other", default_width=200, default_height=100)
    window.set_child(Gtk.Entry())
    window.present()
app = Gtk.Application(application_id="ruwel.popup.check.other")
app.connect("activate", show)
app.run([])
'''
PAGE_UP, PAGE_DOWN, INSERT = 0xff55, 0xff56, 0xff63
parser = argparse.ArgumentParser()
parser.add_argument('--app', required=True, help='the popup_check binary')
parser.add_argument('--logs', required=True, help='a directory for the logs and the screenshots')
args = parser.parse_args()
os.makedirs(args.logs, exist_ok=True)
log = lambda name: os.path.join(args.logs, name)
env = {k: v for k, v in os.environ.items() if k not in ('DISPLAY', 'WAYLAND_DISPLAY')}
procs = []
failed = False


def spawn(argv, name, env=env):
    p = subprocess.Popen(argv, stdout=open(log(name), 'w'), stderr=subprocess.STDOUT, env=env)
    procs.append(p)
    return p


def stop(code):
    for p in reversed(procs):
        p.terminate()
    time.sleep(1)
    for p in procs:
        if p.poll() is None:
            p.kill()
    sys.exit(code)


def check(ok, what):
    global failed
    failed |= not ok
    print(f'{"PASS" if ok else "FAIL"} {what}', flush=True)
    return ok


spawn(['pipewire'], 'pipewire.log')
spawn(['wireplumber'], 'wireplumber.log')
time.sleep(1)
# --unsafe-mode lets gtouch.py take screenshots.
spawn(['gnome-shell', '--headless', '--unsafe-mode', '--wayland', '--no-x11', '--virtual-monitor', '800x600',
       '--wayland-display', 'wayland-popups'], 'gnome-shell.log')
for _ in range(80):
    if os.path.exists(os.path.join(os.environ['XDG_RUNTIME_DIR'], 'wayland-popups')):
        break
    time.sleep(0.25)
time.sleep(3)
driver = subprocess.Popen([sys.executable, os.path.join(HERE, 'gtouch.py')], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, env=env)
procs.append(driver)
print('keyboard:', driver.stdout.readline().strip(), flush=True)


def send(*lines):
    """Sends commands to gtouch.py, one reply per command."""
    for line in lines:
        driver.stdin.write(line + '\n')
        driver.stdin.flush()
        reply = driver.stdout.readline().strip()
        if not reply.startswith(('ok', 'overview')):
            print('driver:', reply, flush=True)
            stop(1)


class Shot:
    """A screenshot: the grey levels of a part of it, as rows of bytes."""

    def __init__(self, name):
        path = log(name + '.png')
        send('shot ' + path)
        self.image = GdkPixbuf.Pixbuf.new_from_file(path)
        self.data, self.stride, self.n = self.image.get_pixels(), self.image.get_rowstride(), self.image.get_n_channels()

    def corner(self):
        """Where the app's magenta square starts."""
        for y in range(self.image.get_height()):
            row = self.data[y * self.stride:(y + 1) * self.stride]
            for x in range(self.image.get_width()):
                if row[x * self.n:x * self.n + 3] == b'\xff\x00\xff':
                    return x, y
        return None

    def part(self, x, y, w, h):
        # Green stands for the grey level: the parts it reads are grey, blue or white.
        return [self.data[row * self.stride + x * self.n + 1:row * self.stride + (x + w) * self.n:self.n] for row in range(y, y + h)]


def run(mode, extra):
    """The checks on one run of the app."""
    name = mode.replace(' ', '-')
    app = spawn([args.app], name + '.log', env=dict(env, WAYLAND_DISPLAY='wayland-popups', RUST_BACKTRACE='1', **extra))

    def told(what):
        """The last line the app printed that starts with `what`, without it."""
        found = [line for line in open(log(name + '.log')).read().splitlines() if line.startswith(what)]
        return found[-1][len(what):].strip() if found else None

    def lives(when):
        code = app.poll()
        if code is None:
            return True
        why = [line for line in open(log(name + '.log')).read().splitlines() if 'panicked at' in line or 'index out of bounds' in line]
        return check(False, f'{mode}: the app lives {when} (it ended with status {code}: {" ".join(why)})')

    for _ in range(40):
        if told('RECT field ') or app.poll() is not None:
            break
        time.sleep(0.25)
    time.sleep(1.5)
    if not lives('when its dialog opens'):
        return
    at = Shot(name + '-start').corner()
    corner = told('RECT corner ')
    if at is None or corner is None:
        check(False, f'{mode}: the window is on the screen')
        return
    corner = [float(v) for v in corner.split()]

    def place(part, grow=0):
        x, y, w, h = [float(v) for v in told('RECT ' + part + ' ').split()]
        return [round(at[0] + x - corner[0]) - grow, round(at[1] + y - corner[1]) - grow, round(w) + 2 * grow, round(h) + 2 * grow]

    def burst(tag):
        """Screenshots over more than one blink of the caret (a second)."""
        shots = []
        start = time.monotonic()
        while time.monotonic() - start < 1.6:
            shots.append(Shot(f'{name}-{tag}-{len(shots)}'))
            send('sleep 60')
        return shots

    def looks(shots, part):
        return {b''.join(s.part(*place(part))) for s in shots}

    def blinks(shots):
        """Whether the field has two looks, which differ in a line one or two pixels wide."""
        seen = [s.part(*place('field')) for s in shots]
        columns = {x for rows in seen for a, b in zip(rows, seen[0]) if a != b for x in range(len(a)) if a[x] != b[x]}
        return bool(columns) and max(columns) - min(columns) <= 1

    def without_caret(shots, part):
        """The part with the lightest of each pixel, so without a caret that blinks."""
        return [bytes(map(max, *rows)) for rows in zip(*(s.part(*place(part)) for s in shots))]

    for c in TYPED:
        send(f'key {ord(c):#x}', 'sleep 150')
    send('sleep 300')
    if not lives('while a text is typed into its dialog'):
        return
    check(told('TEXT ') == TYPED, f'{mode}: the field holds the typed text ({told("TEXT ")!r})')
    shots = burst('typed')
    if not lives('while the caret blinks'):
        return
    check(True, f'{mode}: the app lives while a text is typed and the caret blinks')
    check(blinks(shots), f'{mode}: the caret in the dialog blinks ({len(looks(shots, "field"))} looks in {len(shots)} screenshots)')
    for part, where in (('dialog_pulse', 'in the dialog'), ('window_pulse', 'in the window behind it')):
        n = len(looks(shots, part))
        check(n >= 3, f'{mode}: the square {where} pulses ({n} looks)')

    send(f'key {PAGE_DOWN:#x}', 'sleep 500', f'key {ord("w"):#x}', 'sleep 300')
    if not lives('with a second popup open'):
        return
    if check(told('RECT over_pulse ') is not None, f'{mode}: a second popup opens over the dialog'):
        over = burst('two-popups')
        n = len(looks(over, 'over_pulse'))
        check(n >= 3, f'{mode}: its square pulses ({n} looks)')
        check(blinks(over), f'{mode}: the caret in the dialog blinks behind it')
    send(f'key {PAGE_DOWN:#x}', 'sleep 300', f'key {ord("j"):#x}', 'sleep 300')
    if not lives('when the second popup closes'):
        return
    check(told('TEXT ') == TYPED + 'wj', f'{mode}: the field takes keys with the second popup open and after it ({told("TEXT ")!r})')

    kept = burst('kept')
    # The dialog closes and opens again: a new surface, which draws the same text in one frame.
    send(f'key {PAGE_UP:#x}', 'sleep 500', f'key {PAGE_UP:#x}', 'sleep 800')
    if not lives('when the dialog opens again'):
        return
    fresh = burst('fresh')
    for part in ('dialog_title', 'label', 'field'):
        a, b = without_caret(kept, part), without_caret(fresh, part)
        dark = [sum(v < 128 for row in rows for v in row) for rows in (a, b)]
        differ = sum(x != y for r, q in zip(a, b) for x, y in zip(r, q))
        check(differ == 0 and dark[1] > 40, f'{mode}: the {part} keeps its letters ({dark[0]} dark pixels, {dark[1]} when the dialog opens again, {differ} differ)')
    if not lives('to the end'):
        return

    # The dialog's left edge, which the other window leaves free.
    x, y, _, h = place('dialog')
    for rests in (False, True):
        what = 'on which the pointer rested' if rests else 'the pointer comes to'
        other = spawn([sys.executable, '-c', OTHER], name + '-other.log', env=dict(env, WAYLAND_DISPLAY='wayland-popups'))
        send('sleep 3000')
        before = told('TEXT ')
        send(f'key {ord("n"):#x}', 'sleep 300')
        if not check(told('TEXT ') == before, f'{mode}: the other window has the keyboard'):
            return
        if rests:
            send(f'point {x + 5} {y + h / 2}', 'sleep 500')
        send(f'click {x + 5} {y + h / 2}', 'sleep 500', f'key {ord("y"):#x}', 'sleep 300')
        check(told('TEXT ') == before + 'y', f'{mode}: a click on a dialog {what} gives its field the keyboard ({told("TEXT ")!r})')
        other.terminate()
        other.wait(10)
        send('point 780 580', 'sleep 300')

    send(f'key {PAGE_DOWN:#x}', 'sleep 500')
    check(told('RECT over_pulse ') is not None and app.poll() is None, f'{mode}: the second popup opens again')
    send(f'key {INSERT:#x}')
    try:
        code = app.wait(10)
    except subprocess.TimeoutExpired:
        code = 'none'
        app.kill()
    errors = [line for line in open(log(name + '.log')).read().splitlines() if ': error ' in line]
    check(code == 0 and not errors, f'{mode}: the app quits with two popups open (status {code}{"".join(", " + e for e in errors)})')


# GNOME Shell starts in the overview. Mutter makes its virtual keyboard at the first key (0xffe1 is
# the left Shift key), and its pointer at the first move, in the corner that opens the overview.
send('point 780 580', 'overview off', 'sleep 6000', 'key 0xffe1', 'overview off', 'sleep 1500')
run('partial frames', {})
run('whole frames', {'RUNE_WHOLE_FRAMES': '1'})
driver.stdin.write('quit\n')
driver.stdin.flush()
stop(1 if failed else 0)
