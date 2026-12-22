"""Checks touch on the Wayland popup host on a private headless GNOME Shell (#436).

Run it through run_touch_check.sh, which gives it its own session bus and XDG_RUNTIME_DIR. It
starts its own PipeWire and WirePlumber, GNOME Shell with an 800x600 virtual monitor, the
virtual touchscreen (gtouch.py) and popup_touch_probe, then checks:

1. A tap on item 1 of the menu picks item 1.
2. A finger held on item 0 that the compositor cancels (the overview opens) picks nothing, and
   the host saw `wl_touch.cancel`.

It prints PASS or FAIL for each and exits 1 when one fails. Logs go to --logs.
"""
import argparse
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
parser = argparse.ArgumentParser()
parser.add_argument('--probe', required=True, help='the popup_touch_probe binary')
parser.add_argument('--logs', required=True, help='a directory for the logs')
parser.add_argument('--open', choices=['tap', 'click'], default='tap', help='how to open the menu')
parser.add_argument('--grab', action='store_true',
                    help='let the menu grab (a grab opened by a tap crashes GNOME Shell 50.1: docs/POPUP_HOSTS.md)')
args = parser.parse_args()
os.makedirs(args.logs, exist_ok=True)
log = lambda name: os.path.join(args.logs, name)
runtime_dir = os.environ['XDG_RUNTIME_DIR']
env = {k: v for k, v in os.environ.items() if k not in ('DISPLAY', 'WAYLAND_DISPLAY')}
procs = []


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


spawn(['pipewire'], 'pipewire.log')
spawn(['wireplumber'], 'wireplumber.log')
time.sleep(1)
spawn(['gnome-shell', '--headless', '--wayland', '--no-x11', '--virtual-monitor', '800x600',
       '--wayland-display', 'wayland-touch'], 'gnome-shell.log')
for _ in range(80):
    if os.path.exists(os.path.join(runtime_dir, 'wayland-touch')):
        break
    time.sleep(0.25)
time.sleep(3)
touch = subprocess.Popen([sys.executable, os.path.join(HERE, 'gtouch.py')], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, env=env)
procs.append(touch)
print('touchscreen:', touch.stdout.readline().strip(), flush=True)
trace_file = log('trace.log')
if os.path.exists(trace_file):
    os.remove(trace_file)
probe_env = dict(env, WAYLAND_DISPLAY='wayland-touch', RUNE_POPUP_TRACE='1', RUNE_POPUP_TRACE_FILE=trace_file, RUST_BACKTRACE='1')
if not args.grab:
    probe_env['PROBE_NO_GRAB'] = '1'
spawn([args.probe], 'probe.log', env=probe_env)
time.sleep(4)


def send(*lines):
    """Sends commands to gtouch.py, one reply per command."""
    replies = []
    for line in lines:
        touch.stdin.write(line + '\n')
        touch.stdin.flush()
        reply = touch.stdout.readline().strip()
        replies.append(reply)
        if not reply.startswith(('ok', 'overview')):
            print('touchscreen:', reply, flush=True)
    return replies


def out():
    return open(log('probe.log')).read()


def lines_since(mark):
    return [l for l in out()[mark:].splitlines() if re.match(r'(CELL|OPEN|PICK|PLACED|DISMISSED|INWINDOW)', l)]


def tap(x, y):
    send(f'down 0 {x} {y}', 'sleep 60', 'up 0', 'sleep 400')


# GNOME Shell starts in the overview; the window settles a few seconds after it closes.
send('overview off', 'sleep 8000')
# The first clicks after start can be lost: click the middle of the screen until the window answers.
for _ in range(20):
    mark = len(out())
    send('click 200 300', 'sleep 300')
    if lines_since(mark):
        break
# Mutter makes its virtual touchscreen at the first touch, and the seat's touch capability reaches
# the clients after it, so that first touch is lost. A tap on the empty desktop primes it.
tap(780, 580)
send('sleep 1500')
# Where the window's content is: a tap on its background names the 10 pt cell it hit.
mark = len(out())
tap(205, 305)
cell = [l for l in lines_since(mark) if l.startswith('CELL')]
if not cell:
    print('FAIL: the window got no tap', flush=True)
    stop(1)
cx, cy = map(int, cell[0].split()[1:])
ox, oy = 205 - (cx * 10 + 5), 305 - (cy * 10 + 5)
print(f'window content origin about ({ox}, {oy})', flush=True)
# GNOME Shell puts the popup this far above the asked place: the window's client-side title bar is
# in the parent's window geometry, which the positioner is relative to (docs/POPUP_HOSTS.md). The
# value, 31, was measured with the window code Rune had before it left winit; it is not measured
# again on Rune's own Wayland window (rune-window).
CSD = -31


def open_menu():
    mark = len(out())
    if args.open == 'click':
        # After a touch, the pointer must enter the window again before a click counts.
        send(f'point {ox + 60} {oy + 35}', 'sleep 300', f'click {ox + 80} {oy + 35}', 'sleep 400')
    else:
        tap(ox + 80, oy + 35)
    time.sleep(0.6)
    placed = [l for l in lines_since(mark) if l.startswith('PLACED')]
    if not placed:
        return None
    return [float(v) for v in re.findall(r'[-\d.]+', placed[-1].split('rect=')[1])]


failed = False
rect = open_menu()
if rect is None:
    print('FAIL tap: the menu did not open', flush=True)
    failed = True
else:
    mark = len(out())
    tap(ox + rect[0] + 80, oy + CSD + rect[1] + 60)
    time.sleep(0.5)
    picks = [l for l in lines_since(mark) if l.startswith('PICK')]
    ok = picks == ['PICK 1']
    failed |= not ok
    print(f'{"PASS" if ok else "FAIL"} tap: a tap on item 1 picked {picks}', flush=True)

time.sleep(0.5)
rect = open_menu()
if rect is None:
    print('FAIL cancel: the menu did not open', flush=True)
    failed = True
else:
    mark = len(out())
    send(f'down 0 {ox + rect[0] + 80} {oy + CSD + rect[1] + 20}', 'sleep 100')
    # The overview opening takes the touch from the app, as a system gesture does.
    send('overview on', 'sleep 800', 'overview off', 'sleep 800', 'up 0', 'sleep 600')
    picks = [l for l in lines_since(mark) if l.startswith('PICK')]
    trace = open(trace_file).read() if os.path.exists(trace_file) else ''
    cancelled = 'touch-cancel' in trace
    ok = cancelled and not picks
    failed |= not ok
    print(f'{"PASS" if ok else "FAIL"} cancel: wl_touch.cancel seen={cancelled}, picked {picks}', flush=True)

send('quit')
stop(1 if failed else 0)
