#!/usr/bin/env python3
"""The Meteor Police ending played the long way: kids walk through doors,
wait out the residents, get captured on purpose and so on (route A1..H9 of
dumps/WINPATH.md). Only the attic wiring errand in the middle uses room
drops; tools/win_police.py covers its sentences too.
"""
import sys
from play import World, Failed

DIGITS = {0: (19, 12), 1: (16, 6), 2: (19, 6), 3: (22, 6), 4: (16, 8), 5: (19, 8),
          6: (22, 8), 7: (16, 10), 8: (19, 10), 9: (22, 10)}
SYMBOLS = {n: (57 + 3 * (n % 2), 3 + 2 * (n // 2)) for n in range(12)}
B, D = 5, 3
ED, EDNA, GREEN, PURPLE = 11, 10, 14, 13

w = World()


def room(kid):
    return w.state(kid)['room']


def go(kid, door, to, verb='walk_to', frames=150):
    """Walk through a door (opening it first if asked) and check where we end up."""
    # A cutscene starting elsewhere cancels a walk, as it does in the
    # original game; the player would simply click again.
    for attempt in range(3):
        w.idle(kid)
        w.do(kid, verb, door, frames=frames)
        for _ in range(20):
            if room(kid) == to:
                break
            w.wait(20)
        if room(kid) == to:
            break
        print('      (retrying walk through %d)' % door)
    w.check('kid %d went through %d into room %d' % (kid, door, to), room(kid) == to)
    w.idle(kid)


def through(kid, door, to):
    if not w.st08(door):
        w.do(kid, 'open', door)
    go(kid, door, to)


def security(kid, pad):
    """The steel door on the second floor asks for a code from the manual."""
    w.start(kid, 'use', pad)
    w.until('security keypad', lambda: w.var(69) == 1, limit=4000)
    w.wait(90)
    code = [w.var(n) for n in (63, 64, 65, 66)]
    w.press(kid, [SYMBOLS[c] for c in code], 60)
    w.until('security keypad closes', lambda: w.var(69) == 0, limit=4000)
    w.wait(200)
    w.idle(kid)
    w.check('security door is open', w.st08(182) and w.st08(193))


try:
    w.join(D)
    w.join(B)

    # A: front door
    go(D, 258, 1)
    go(B, 258, 1)
    w.do(D, 'pull', 54)
    w.do(D, 'pick_up', 55)
    w.has(D, 55, 'Dave has the front door key')
    w.do(D, 'use', 55, 61, frames=250)
    w.check('front door is open', w.st08(61))
    go(D, 61, 10)
    go(B, 61, 10)

    # B: radio tube, basement key, wax fruit
    through(B, 70, 3)
    w.do(B, 'open', 72)
    w.do(B, 'pick_up', 73)
    w.has(B, 73, 'Bernard has the radio tube')
    go(B, 71, 10)
    w.do(B, 'push', 351)
    w.check('gargoyle opens the basement door', w.st08(69))
    go(D, 69, 8)
    w.do(D, 'turn_on', 335)
    w.do(D, 'pick_up', 158)
    w.has(D, 158, 'Dave has the silver key')
    go(D, 154, 10)
    go(D, 230, 11)
    through(D, 180, 14)
    w.do(D, 'pick_up', 198)
    w.has(D, 198, 'Dave has the wax fruit')
    go(D, 197, 11)

    # C: security door
    security(D, 500)
    go(D, 182, 13)

    # D: pantry, feed Green Tentacle
    go(D, 193, 11)
    go(D, 179, 10)
    w.until('Edna has left the kitchen', lambda: not w.running(152) and w.actor(EDNA)['room'] != 7,
            limit=60000, step=100)
    w.idle(D)
    through(D, 68, 7)
    w.do(D, 'pick_up', 84)
    w.has(D, 84, 'Dave has the flashlight')
    through(D, 82, 37)
    through(D, 98, 36)
    w.do(D, 'pick_up', 130)
    w.has(D, 130, 'Dave has the fruit drinks')
    w.do(D, 'use', 125, 158, frames=250)
    w.check('pool door is open', w.st08(125))
    go(D, 124, 37)
    go(D, 95, 7)
    go(D, 81, 10)
    go(D, 230, 11)
    if not w.st08(182):
        security(D, 500)
    go(D, 182, 13)
    go(D, 194, 12)
    w.shot(D, 'walk_green')
    w.step('Green Tentacle ate the wax fruit', D, 'give', 198, GREEN, lambda: w.var(98) >= 7, frames=250)
    w.step('Green Tentacle is satisfied', D, 'give', 130, GREEN, lambda: w.var(99) == 1, frames=250)
    w.until('Green Tentacle steps aside', lambda: w.var(105) == 0, limit=6000)

    def up(kid):
        """Second floor hall to the third floor landing, through the steel door."""
        if not w.st08(182):
            security(kid, 500)
        go(kid, 182, 13)

    def down(kid):
        if not w.st08(193):
            security(kid, 540)
        go(kid, 193, 11)

    def settled(actor, home, scripts):
        return w.actor(actor)['room'] in home and not any(w.running(n) for n in scripts)

    # E: top floor
    w.until('Edna is in her room', lambda: settled(EDNA, (19, 0), (38, 40)), limit=40000, step=100)
    go(D, 457, 38)
    go(B, 230, 11)
    up(B)
    go(B, 194, 12)
    go(B, 457, 38)
    through(B, 463, 25)
    w.step('Bernard is strong', B, 'use', 111, 0, lambda: w.var(184) & (1 << B), frames=400)
    go(B, 109, 38)
    through(B, 460, 21)
    w.step('tube is in the radio', B, 'fix', 398, 73, lambda: w.obj(73)['owner'] == 14)
    w.step('radio is on', B, 'turn_on', 399, 0, lambda: w.var(172) == 1)
    through(D, 463, 25)
    w.until('Weird Ed goes for his package',
            lambda: (w.running(87) or w.running(95)) and w.actor(ED)['room'] not in (26, 38),
            limit=80000, step=50)
    go(D, 109, 38)
    through(D, 462, 26)
    w.step('Dave has the hamster', D, 'pick_up', 34, 0, lambda: 34 in w.inv(D))
    w.step('Dave has the card key', D, 'pick_up', 104, 0, lambda: 104 in w.inv(D))
    go(D, 39, 38)
    go(D, 463, 25)
    w.until('Weird Ed is back in his room', lambda: settled(ED, (26,), (87, 95, 98)), limit=80000, step=100)
    print('top floor done')

    # Attic wiring errand, with room drops (see tools/win_police.py).
    w.idle(B)
    w.idle(D)
    w.tp(D, 21, 22, 60)
    w.step('Dave gave Bernard the flashlight', D, 'give', 84, B, lambda: 84 in w.inv(B))
    w.tp(B, 20, 60, 60)
    w.step('Bernard has the yellow key', B, 'pick_up', 215, 0, lambda: 215 in w.inv(B))
    w.tp(B, 16, 30, 62)
    w.do(B, 'open', 144, frames=300)
    w.step('trunk is open', B, 'unlock', 151, 215, lambda: w.st08(151))
    w.step('Bernard has the tools', B, 'pick_up', 152, 0, lambda: 152 in w.inv(B))
    w.tp(B, 2, 20, 60)
    w.do(B, 'pick_up', 142)
    w.step('Bernard has the batteries', B, 'open', 142, 0, lambda: 167 in w.inv(B))
    w.step('batteries are in the flashlight', B, 'use', 167, 84, lambda: w.var(50) == 2)
    w.step('flashlight is on', B, 'turn_on', 84, 0, lambda: w.var(156) == 1)
    w.tp(B, 14, 20, 60)
    w.step('Bernard has the paint remover', B, 'pick_up', 200, 0, lambda: 200 in w.inv(B))
    w.tp(B, 27, 30, 60)
    w.do(B, 'use', 200, 101)
    w.step('attic door is open', B, 'open', 102, 0, lambda: w.st08(102))
    w.tp(B, 15, 20, 60)
    w.tp(D, 8, 20, 60)
    w.do(D, 'open', 156)
    w.step('power is off', D, 'turn_off', 157, 0, lambda: w.st08(157))
    w.step('wires are fixed', B, 'fix', 225, 152, lambda: w.st08(225))
    w.step('power is back on', D, 'turn_on', 157, 0, lambda: not w.st08(157))
    w.tp(D, 25, 20, 60)
    w.tp(B, 21, 20, 60)
    w.step('radio is on again', B, 'turn_on', 399, 0, lambda: w.var(172) == 1)
    w.until('Dr Fred plays Meteor Mess', lambda: w.var(59) != 100, limit=80000, step=100)
    code = [w.var(n) for n in (59, 60, 61, 62)]
    print('lab code:', code)

    # F: drain the pool, glowing key
    go(B, 465, 38)
    go(B, 229, 12)
    go(B, 456, 13)
    down(B)
    go(B, 179, 10)
    through(B, 67, 1)
    w.step('grating is open', B, 'open', 53, 0, lambda: w.st08(53))
    go(B, 53, 29)
    go(D, 109, 38)
    go(D, 229, 12)
    go(D, 456, 13)
    down(D)
    go(D, 179, 10)
    through(D, 68, 7)
    through(D, 82, 37)
    through(D, 98, 36)
    w.step('water valve is open', B, 'turn_on', 66, 0, lambda: w.st08(66))
    w.until('pool is empty', lambda: w.st08(139), limit=4000)
    through(D, 125, 6)
    go(D, 172, 2)
    w.step('Dave has the glowing key', D, 'pick_up', 141, 0, lambda: 141 in w.inv(D))
    go(D, 171, 6)
    w.step('water valve is closed', B, 'turn_off', 66, 0, lambda: not w.st08(66))
    w.until('pool is full again', lambda: not w.st08(139) and not w.running(12), limit=4000)
    print('pool done')

    # G: dungeon and the call
    go(B, 234, 1)
    through(B, 61, 10)
    go(B, 230, 11)
    up(B)
    go(B, 194, 12)
    go(B, 457, 38)
    through(B, 460, 21)
    go(D, 137, 36)
    go(D, 124, 37)
    go(D, 95, 7)
    go(D, 81, 10)
    go(D, 230, 11)
    up(D)
    go(D, 194, 12)
    go(D, 457, 38)
    w.until('Edna is in her room', lambda: settled(EDNA, (19,), (35, 38, 40)), limit=40000, step=100)
    if not w.st08(461):
        w.do(D, 'open', 461)
    w.start(D, 'walk_to', 461)
    w.until('Edna throws Dave in the dungeon', lambda: room(D) == 4 and not w.running(37), limit=20000)
    w.idle(D)
    w.shot(D, 'walk_dungeon')
    w.has(D, 141, 'Dave still has the glowing key in the dungeon')
    w.step('top padlock is open', D, 'use', 161, 141, lambda: w.st08(161))
    w.step('bottom padlock is open', D, 'use', 162, 141, lambda: w.st08(162))
    w.step('outer dungeon door is open', D, 'open', 160, 0, lambda: w.st08(160))
    w.start(D, 'open', 163)
    w.until('keypad for the inner door', lambda: w.var(69) == 1, limit=3000)
    w.press(D, [DIGITS[d] for d in code], 20)
    w.until('keypad closes', lambda: w.var(69) == 0, limit=3000)
    w.idle(D)
    w.check('inner dungeon door is open', w.st08(163))

    number = [w.var(n) for n in (77, 78, 79, 80)]
    w.do(B, 'read', 397, frames=200)
    w.start(B, 'use', 399)
    w.until('keypad for the radio', lambda: w.var(69) == 1, limit=3000)
    w.press(B, [DIGITS[d] for d in number], 20)
    w.until('call goes through', lambda: w.running(136), limit=6000)
    print('police are on their way')
    w.until('police have been', lambda: w.var(162) == 3 and not w.running(43), limit=80000, step=100)

    # H: lab
    w.step('Dave has the badge', D, 'pick_up', 214, 0, lambda: 214 in w.inv(D))
    go(D, 163, 31)
    w.shot(D, 'walk_purple')
    w.step('Purple Tentacle is gone', D, 'give', 214, PURPLE, lambda: w.var(151) == 1, frames=300, tries=6)
    w.until('Purple Tentacle has left', lambda: not w.running(49) and not w.running(157), limit=6000)
    through(D, 168, 30)
    w.step('door to the meteor is open', D, 'use', 415, 104, lambda: w.st08(255), frames=250)
    go(D, 255, 51)
    w.shot(D, 'walk_room51')
    w.start(D, 'turn_off', 176)
    w.until('the winning ending starts', lambda: w.running(63), limit=20000)
    w.check('win ending (script 63) is running', True)
    w.wait(400)
    w.shot(D, 'walk_end_dave')
    w.shot(B, 'walk_end_bernard')
except Failed as e:
    print('STOPPED:', e)
    w.e.send(b'D\x00')
    w.wait(5)
    for kid in w.players:
        try:
            print(kid, w.state(kid))
            w.shot(kid, 'walk_fail_%d' % kid)
        except Exception:
            pass
    sys.exit(1)
finally:
    w.close()
