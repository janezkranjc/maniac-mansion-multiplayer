#!/usr/bin/env python3
"""Win by launching the meteor into space in the Edsel's trunk.

Jeff (7) puts on the radiation suit and handles the meteor. Bernard (5) is
a second player who must come through unharmed: in the original game the
suit removes every other kid and destroys what they carry.
Kids are dropped into rooms; every state change goes through sentences.
"""
import sys
from play import World, Failed

J, B = 7, 5
w = World()
try:
    w.join(J)
    w.join(B)

    # Bernard: front door key in his pocket, then gets strong and opens the garage.
    w.tp(B, 1, 45, 60)
    w.do(B, 'pull', 54)
    w.step('Bernard has the front door key', B, 'pick_up', 55, 0, lambda: 55 in w.inv(B))
    w.tp(B, 25, 20, 60)
    w.step('Bernard is strong', B, 'use', 111, 0, lambda: w.var(184) & (1 << B), frames=400)
    w.tp(B, 16, 30, 62)
    w.do(B, 'open', 144, frames=300)
    w.shot(B, 'edsel_garage')

    # Jeff: yellow key, lab, suit.
    w.tp(J, 20, 60, 60)
    w.step('Jeff has the yellow key', J, 'pick_up', 215, 0, lambda: 215 in w.inv(J))
    w.tp(J, 31, 20, 62)
    w.step('lab door is open', J, 'open', 168, 0, lambda: w.st08(168))
    w.do(J, 'walk_to', 168, frames=200)
    w.check('Jeff is in the lab', w.state(J)['room'] == 30)
    w.do(J, 'open', 170)
    w.shot(J, 'edsel_locker')
    w.do(J, 'pick_up', 269, frames=100)
    s = w.state(J)
    print(s)
    w.shot(J, 'edsel_suit')
    w.check('Jeff wears the radiation suit', s['kid'] == 8 and s['room'] == 30 and w.var(0) is not None)
    w.check('the yellow key came along into the suit', 215 in s['inv'])
    sb = w.state(B)
    print(sb)
    w.check('Bernard is still in the world with his things', sb['room'] == 16 and 55 in sb['inv'] and sb['costume'] == 5)
    w.do(B, 'walk_to', 144, frames=100)
    w.check('Bernard can still act', w.state(B)['userput'] > 0)

    # Meteor room.
    w.tp(J, 51, 20, 60)
    w.shot(J, 'edsel_room51')
    w.start(J, 'turn_off', 176)
    w.until('Dr Fred is free', lambda: not w.running(126) and w.var(108) == 2, limit=20000)
    w.idle(J)
    w.step('suit holds the meteor', J, 'pick_up', 45, 0, lambda: w.var(162) == 1 and 45 in w.inv(J), frames=250)

    # Garage.
    w.tp(J, 16, 35, 62)
    w.shot(J, 'edsel_car')
    w.step('trunk is open', J, 'unlock', 151, 215, lambda: w.st08(151))
    w.step('meteor is in the trunk', J, 'use', 151, 45, lambda: w.var(162) == 2)
    w.step('trunk is closed', J, 'close', 151, 0, lambda: not w.st08(151))
    w.start(J, 'use', 340, 215)
    w.until('the winning ending starts', lambda: w.running(63), limit=30000)
    w.check('win ending (script 63) is running', True)
    w.wait(300)
    w.shot(J, 'edsel_end_jeff')
    w.shot(B, 'edsel_end_bernard')
    try:
        w.wait(40000)
        w.check('world restarts after the ending', False)
    except SystemExit:
        w.check('world restarts after the ending', any(ev.get('ev') == 'reset' for ev in w.events))
except Failed as e:
    print('STOPPED:', e)
    w.e.send(b'D\x00')
    try:
        w.wait(5)
        for kid in w.players:
            print(kid, w.state(kid))
            w.shot(kid, 'edsel_fail_%d' % kid)
    except BaseException:
        pass
    sys.exit(1)
finally:
    w.close()
