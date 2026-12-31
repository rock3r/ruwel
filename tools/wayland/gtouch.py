"""A virtual touchscreen on a headless GNOME Shell, through Mutter's RemoteDesktop D-Bus API.

Run on the compositor's own session bus (touch_check.py and popup_check.py start it). It makes a RemoteDesktop
session and a ScreenCast session of the first monitor, then reads one command per line from stdin:
  down SLOT X Y | move SLOT X Y | up SLOT        a finger (NotifyTouchDown, Motion, Up)
  point X Y | click X Y | key KEYSYM             the virtual pointer and keyboard
  button 1|3 1|0                                 the primary or secondary button goes down or up
  overview [on|off]                              read or set org.gnome.Shell.OverviewActive
  shot PATH                                      the screen as a PNG (needs gnome-shell --unsafe-mode)
  sleep MS | quit
X and Y are in the monitor's logical pixels. It answers each command with one line: "ok ...",
"overview <state>" or "error ...". It needs python3-gi.
"""
import sys
import time

from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)


def call(name, path, iface, method, args=None, reply=None):
    return bus.call_sync(name, path, iface, method, args, GLib.VariantType(reply) if reply else None,
                         Gio.DBusCallFlags.NONE, 10000, None)


def wait(name):
    for _ in range(100):
        owner = call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner',
                     GLib.Variant('(s)', (name,)), '(b)')
        if owner.unpack()[0]:
            return
        time.sleep(0.2)
    sys.exit(f'no {name}')


wait('org.gnome.Mutter.RemoteDesktop')
wait('org.gnome.Mutter.DisplayConfig')
state = call('org.gnome.Mutter.DisplayConfig', '/org/gnome/Mutter/DisplayConfig', 'org.gnome.Mutter.DisplayConfig',
             'GetCurrentState', None, '(ua((ssss)a(siiddada{sv})a{sv})a(iiduba(ssss)a{sv})a{sv})').unpack()
connector = state[1][0][0][0]
RD = 'org.gnome.Mutter.RemoteDesktop'
SC = 'org.gnome.Mutter.ScreenCast'
rd = call(RD, '/org/gnome/Mutter/RemoteDesktop', RD, 'CreateSession', None, '(o)').unpack()[0]
sid = call(RD, rd, 'org.freedesktop.DBus.Properties', 'Get', GLib.Variant('(ss)', (RD + '.Session', 'SessionId')),
           '(v)').unpack()[0]
sc = call(SC, '/org/gnome/Mutter/ScreenCast', SC, 'CreateSession',
          GLib.Variant('(a{sv})', ({'remote-desktop-session-id': GLib.Variant('s', sid)},)), '(o)').unpack()[0]
stream = call(SC, sc, SC + '.Session', 'RecordMonitor', GLib.Variant('(sa{sv})', (connector, {})), '(o)').unpack()[0]
call(RD, rd, RD + '.Session', 'Start')
print(f'ready connector={connector} stream={stream}', flush=True)
for line in sys.stdin:
    w = line.split()
    if not w:
        continue
    try:
        if w[0] == 'down':
            call(RD, rd, RD + '.Session', 'NotifyTouchDown', GLib.Variant('(sudd)', (stream, int(w[1]), float(w[2]), float(w[3]))))
        elif w[0] == 'move':
            call(RD, rd, RD + '.Session', 'NotifyTouchMotion', GLib.Variant('(sudd)', (stream, int(w[1]), float(w[2]), float(w[3]))))
        elif w[0] == 'up':
            call(RD, rd, RD + '.Session', 'NotifyTouchUp', GLib.Variant('(u)', (int(w[1]),)))
        elif w[0] == 'key':
            for down in (True, False):
                call(RD, rd, RD + '.Session', 'NotifyKeyboardKeysym', GLib.Variant('(ub)', (int(w[1], 0), down)))
        elif w[0] == 'point':
            call(RD, rd, RD + '.Session', 'NotifyPointerMotionAbsolute', GLib.Variant('(sdd)', (stream, float(w[1]), float(w[2]))))
        elif w[0] == 'click':
            call(RD, rd, RD + '.Session', 'NotifyPointerMotionAbsolute', GLib.Variant('(sdd)', (stream, float(w[1]), float(w[2]))))
            for down in (True, False):
                call(RD, rd, RD + '.Session', 'NotifyPointerButton', GLib.Variant('(ib)', (0x110, down)))
                time.sleep(0.05)
        elif w[0] == 'button':
            call(RD, rd, RD + '.Session', 'NotifyPointerButton', GLib.Variant('(ib)', ({'1': 0x110, '3': 0x111}[w[1]], w[2] == '1')))
        elif w[0] == 'overview':
            prop = ('org.gnome.Shell', '/org/gnome/Shell', 'org.freedesktop.DBus.Properties')
            if len(w) > 1:
                call(*prop, 'Set', GLib.Variant('(ssv)', ('org.gnome.Shell', 'OverviewActive', GLib.Variant('b', w[1] == 'on'))))
            got = call(*prop, 'Get', GLib.Variant('(ss)', ('org.gnome.Shell', 'OverviewActive')), '(v)').unpack()[0]
            print('overview', got, flush=True)
            continue
        elif w[0] == 'shot':
            call('org.gnome.Shell', '/org/gnome/Shell/Screenshot', 'org.gnome.Shell.Screenshot', 'Screenshot',
                 GLib.Variant('(bbs)', (False, False, line.split(None, 1)[1].strip())), '(bs)')
        elif w[0] == 'sleep':
            time.sleep(int(w[1]) / 1000)
        elif w[0] == 'quit':
            break
        print('ok', line.strip(), flush=True)
    except GLib.Error as e:
        print('error', line.strip(), e.message, flush=True)
call(RD, rd, RD + '.Session', 'Stop')
