"""Checks touch on the Wayland popup host on a private headless GNOME Shell (#436).

Run it through run_touch_check.sh, which gives it its own session bus and XDG_RUNTIME_DIR. It
starts its own PipeWire and WirePlumber, GNOME Shell with an 800x600 virtual monitor, the
virtual touchscreen (gtouch.py) and popup_touch_probe, then checks:

1. The menu is 2 pt below its button: a tap 3 pt inside item 1's top edge and one 3 pt inside its
   bottom edge both pick item 1.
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
parser.add_argument('--open', choices=['tap', 'click', 'down'], default='tap',
                    help='how to open the menu: a tap, a click, or a finger as it comes down (it lifts once the menu is there)')
parser.add_argument('--grab', action='store_true',
                    help='let the menu grab (opened by touch without --keyboard, that crashes GNOME Shell 50.1: docs/POPUP_HOSTS.md)')
parser.add_argument('--keyboard', action='store_true',
                    help='add a virtual keyboard to the seat, which has only a pointer and a touchscreen without it')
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
shell = spawn(['gnome-shell', '--headless', '--wayland', '--no-x11', '--virtual-monitor', '800x600',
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
if args.open == 'down':
    probe_env['PROBE_OPEN_ON_DOWN'] = '1'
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


def die_with_shell():
    """Stops the run when GNOME Shell is gone, with how it ended."""
    code = shell.poll()
    if code is not None:
        print(f'FAIL: GNOME Shell ended with status {code}', flush=True)
        stop(1)


def tap(x, y):
    send(f'down 0 {x} {y}', 'sleep 60', 'up 0', 'sleep 400')


# GNOME Shell starts in the overview; the window settles a few seconds after it closes.
send('overview off', 'sleep 8000')
if args.keyboard:
    # Mutter makes its virtual keyboard at the first key. 0xffe1 is the left Shift key.
    send('key 0xffe1', 'sleep 500')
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
# Where the window's content is: a tap on its background names the 10 pt cell it hit. Tapping one
# point further until the cell changes finds the cell's edge.
def cell(x, y):
    mark = len(out())
    tap(x, y)
    hit = [l for l in lines_since(mark) if l.startswith('CELL')]
    if not hit:
        print(f'FAIL: the window got no tap at {x}, {y}', flush=True)
        stop(1)
    return tuple(map(int, hit[0].split()[1:]))


def edge(axis):
    at = [205, 305]
    first = cell(*at)[axis]
    while cell(*at)[axis] == first:
        at[axis] += 1
    return at[axis] - (first + 1) * 10


ox, oy = edge(0), edge(1)
print(f'window content origin ({ox}, {oy})', flush=True)
# In the content the button is at 20..140 x 20..50 (popup_touch_probe.rs), and the menu, 2 pt below
# it, has rows of 40 pt.
MENU = (ox + 20, oy + 52)


def open_menu():
    """Opens the menu. Whether it came."""
    mark = len(out())
    if args.open == 'click':
        # After a touch, the pointer must enter the window again before a click counts.
        send(f'point {ox + 60} {oy + 35}', 'sleep 300', f'click {ox + 80} {oy + 35}', 'sleep 400')
    elif args.open == 'down':
        send(f'down 0 {ox + 80} {oy + 35}', 'sleep 800')
        die_with_shell()
        send('up 0', 'sleep 400')
    else:
        tap(ox + 80, oy + 35)
    time.sleep(0.6)
    die_with_shell()
    return any(l.startswith('PLACED') for l in lines_since(mark))


failed = False
for edge_name, y in (('top', 43), ('bottom', 77)):
    if not open_menu():
        print('FAIL place: the menu did not open', flush=True)
        failed = True
        continue
    mark = len(out())
    tap(MENU[0] + 80, MENU[1] + y)
    time.sleep(0.5)
    picks = [l for l in lines_since(mark) if l.startswith('PICK')]
    ok = picks == ['PICK 1']
    failed |= not ok
    print(f'{"PASS" if ok else "FAIL"} place: a tap 3 pt inside the {edge_name} of item 1 picked {picks}', flush=True)

time.sleep(0.5)
if not open_menu():
    print('FAIL cancel: the menu did not open', flush=True)
    failed = True
else:
    mark = len(out())
    send(f'down 0 {MENU[0] + 80} {MENU[1] + 20}', 'sleep 100')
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
