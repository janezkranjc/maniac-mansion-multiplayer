#!/usr/bin/env python3
"""Win by calling the Meteor Police.

Every sentence the ending depends on is issued through the game's own
sentence script; kids are dropped into rooms instead of walking between
them. Bernard (5) does the technical work, Dave (3) the basement, the
dungeon and the final switch.
"""
import sys
from play import World, Failed

DIGITS = {0: (19, 12), 1: (16, 6), 2: (19, 6), 3: (22, 6), 4: (16, 8), 5: (19, 8),
          6: (22, 8), 7: (16, 10), 8: (19, 10), 9: (22, 10)}
B, D = 5, 3

w = World()
try:
    w.join(B)
    w.join(D)

    # --- Radio: tube from the living room into the radio upstairs.
    w.tp(B, 3, 20, 60)
    w.do(B, 'open', 72)
    w.do(B, 'pick_up', 73)
    w.has(B, 73, 'Bernard took the radio tube')
    w.tp(B, 21, 20, 60)
    w.do(B, 'fix', 398, 73)
    w.check('tube is in the radio', w.obj(73)['owner'] == 14)
    w.do(B, 'turn_on', 399)
    w.check('radio is on', w.var(172) == 1)

    # --- Lab door code: it only exists once Dr Fred has played Meteor Mess,
    # which needs the attic wiring fixed (tools, flashlight, power off).
    w.tp(B, 25, 20, 60)
    w.do(B, 'use', 111, frames=300)
    w.check('Bernard is strong', w.var(184) & (1 << B))
    w.tp(B, 20, 60, 60)
    w.do(B, 'pick_up', 215)
    w.has(B, 215, 'Bernard took the yellow key')
    w.tp(B, 16, 30, 62)
    w.shot(B, 'win_garage0')
    w.do(B, 'open', 144, frames=300)
    w.shot(B, 'win_garage1')
    w.do(B, 'unlock', 151, 215)
    w.check('trunk is open', w.st08(151))
    w.do(B, 'pick_up', 152)
    w.has(B, 152, 'Bernard took the tools')
    w.tp(B, 7, 20, 60)
    w.do(B, 'pick_up', 84)
    w.has(B, 84, 'Bernard took the flashlight')
    w.tp(B, 2, 20, 60)
    w.do(B, 'pick_up', 142)
    w.do(B, 'open', 142)
    w.has(B, 167, 'Bernard took the batteries out of the radio')
    w.do(B, 'use', 167, 84)
    w.check('batteries are in the flashlight', w.var(50) == 2)
    w.do(B, 'turn_on', 84)
    w.check('flashlight is on', w.var(156) == 1)
    w.tp(B, 14, 20, 60)
    w.do(B, 'pick_up', 200)
    w.has(B, 200, 'Bernard took the paint remover')
    w.tp(B, 27, 30, 60)
    w.do(B, 'use', 200, 101)
    w.do(B, 'open', 102)
    w.check('attic door is open', w.st08(102))
    w.tp(B, 15, 20, 60)
    w.shot(B, 'win_attic')

    w.tp(D, 8, 20, 60)
    w.do(D, 'turn_on', 335)
    w.do(D, 'open', 156)
    w.do(D, 'turn_off', 157)
    w.check('power is off', w.st08(157))
    w.do(B, 'fix', 225, 152)
    w.check('wires are fixed', w.st08(225))
    w.do(D, 'turn_on', 157)
    w.check('power is back on', not w.st08(157))
    w.tp(D, 10, 20, 60)   # out of the basement before Purple Tentacle looks in
    w.tp(B, 10, 30, 60)

    w.until('Dr Fred plays Meteor Mess', lambda: w.var(59) != 100, limit=80000, step=100)
    code = [w.var(n) for n in (59, 60, 61, 62)]
    print('lab code:', code)
    w.idle(D)
    w.idle(B)

    # --- Dungeon: glowing key from the pool bottom opens the outer door.
    w.tp(D, 2, 20, 60)
    w.do(D, 'pick_up', 141)
    w.has(D, 141, 'Dave took the glowing key')
    w.tp(D, 4, 30, 62)
    w.do(D, 'use', 161, 141)
    w.do(D, 'use', 162, 141)
    w.check('both padlocks are open', w.st08(161) and w.st08(162))
    w.do(D, 'open', 160)
    w.check('outer dungeon door is open', w.st08(160))
    w.start(D, 'open', 163)
    w.until('keypad for the inner door', lambda: w.var(69) == 1, limit=3000)
    w.shot(D, 'win_keypad')
    w.press(D, [DIGITS[d] for d in code], 20)
    w.until('keypad closes', lambda: w.var(69) == 0, limit=3000)
    w.idle(D)
    w.check('inner dungeon door is open', w.st08(163))

    # --- Bernard calls the police.
    w.tp(B, 21, 20, 60)
    w.do(B, 'turn_on', 399)   # the power cut switched it off
    w.check('radio is on again', w.var(172) == 1)
    number = [w.var(n) for n in (77, 78, 79, 80)]
    print('police number:', number)
    w.start(B, 'use', 399)
    w.until('keypad for the radio', lambda: w.var(69) == 1, limit=3000)
    w.press(B, [DIGITS[d] for d in number], 20)
    w.until('call goes through', lambda: w.running(136), limit=6000)
    print('police are on their way')
    w.until('police have been', lambda: w.var(162) == 3 and not w.running(43), limit=80000, step=100)
    w.shot(D, 'win_police_done')

    # --- Dave turns the machine off.
    w.idle(D)
    w.tp(D, 51, 20, 60)
    w.shot(D, 'win_room51')
    w.start(D, 'turn_off', 176)
    w.until('the winning ending starts', lambda: w.running(63), limit=20000)
    w.check('win ending (script 63) is running', True)
    w.wait(400)
    w.shot(D, 'win_end_dave')
    w.shot(B, 'win_end_bernard')

    # After the ending the game restarts itself; here that means the world
    # process exits (the web server then starts a fresh one).
    try:
        w.wait(40000)
        w.shot(D, 'win_after_end')
        w.check('world restarts after the ending', False)
    except SystemExit:
        resets = [ev for ev in w.events if ev.get('ev') == 'reset']
        w.check('world restarts after the ending', len(resets) == 1)
except Failed as e:
    print('STOPPED:', e)
    for kid in w.players:
        try:
            print(kid, w.state(kid))
            w.shot(kid, 'win_fail_%d' % kid)
        except Exception:
            pass
    sys.exit(1)
finally:
    w.close()
