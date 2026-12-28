#!/usr/bin/env python3
"""vpad.py CMD...: a virtual Xbox-360-like pad (uinput) that presses chords for the live check.
Commands: idle S (keep the pad up S seconds) | chord guide+x | chord guide+rb | press x | sleep S.
A chord = Guide down, 150 ms, partner down, 120 ms, partner up, 100 ms, Guide up (a tap, not a hold)."""
import sys, time
from evdev import UInput, AbsInfo, ecodes as e

class U(UInput):
    def _find_device(self, fd): return None   # a stale /dev/input node on this machine kills the lookup

BTN = {'a': e.BTN_SOUTH, 'b': e.BTN_EAST, 'x': e.BTN_NORTH, 'y': e.BTN_WEST, 'lb': e.BTN_TL, 'rb': e.BTN_TR,
       'guide': e.BTN_MODE, 'start': e.BTN_START, 'back': e.BTN_SELECT, 'l3': e.BTN_THUMBL, 'r3': e.BTN_THUMBR}
# Linux's xpad maps X to BTN_NORTH? No: xpad gives X = BTN_X (= BTN_NORTH) and Y = BTN_Y (= BTN_WEST). Keep xpad's.
BTN['x'] = e.BTN_X; BTN['y'] = e.BTN_Y
ax = lambda lo, hi, flat=0: AbsInfo(0, lo, hi, 0, flat, 0)
cap = {e.EV_KEY: sorted(set(BTN.values())),
       e.EV_ABS: [(e.ABS_X, ax(-32768, 32767, 128)), (e.ABS_Y, ax(-32768, 32767, 128)),
                  (e.ABS_RX, ax(-32768, 32767, 128)), (e.ABS_RY, ax(-32768, 32767, 128)),
                  (e.ABS_Z, ax(0, 255)), (e.ABS_RZ, ax(0, 255)),
                  (e.ABS_HAT0X, ax(-1, 1)), (e.ABS_HAT0Y, ax(-1, 1))]}
ui = U(cap, name='Microsoft X-Box 360 pad', vendor=0x045e, product=0x028e, version=0x0114, bustype=e.BUS_USB)
print('vpad up:', ui.device.path if ui.device else '?', flush=True)
time.sleep(2.0)

def down(b): ui.write(e.EV_KEY, BTN[b], 1); ui.syn()
def up(b): ui.write(e.EV_KEY, BTN[b], 0); ui.syn()
def chord(spec):
    a, b = spec.split('+')
    down(a); time.sleep(0.15); down(b); time.sleep(0.12); up(b); time.sleep(0.10); up(a)
    print('chord', spec, 'sent', flush=True)

a = sys.argv[1:]; i = 0
while i < len(a):
    c = a[i]
    if c == 'idle' or c == 'sleep': time.sleep(float(a[i+1])); i += 2
    elif c == 'chord': chord(a[i+1]); i += 2
    elif c == 'press': down(a[i+1]); time.sleep(0.12); up(a[i+1]); i += 2
    else: sys.exit('unknown ' + c)
time.sleep(0.3); ui.close(); print('vpad down', flush=True)
