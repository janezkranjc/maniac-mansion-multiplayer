#!/usr/bin/env python3
"""Win with the publishing contract: Wendy (6) rewrites the meteor's
manuscript, mails it, and gives the meteor the contract that comes back.
Dave (3) is a second player who just has to stay out of room 1 at the
right moments. Kids are dropped into rooms; state changes go through
sentences.
"""
import sys
from play import World, Failed

W, D = 6, 3
METEOR = 16
w = World()
try:
    w.join(D)   # Dave is the host: world scripts look at his room
    w.join(W)
    w.tp(D, 10, 20, 60)

    w.tp(W, 17, 20, 60)
    w.start(W, 'turn_on', 190)
    w.until('TV advert has played', lambda: w.var(185) & 0x4000, limit=20000)
    w.idle(W)
    w.tp(W, 22, 20, 60)
    w.do(W, 'open', 209)
    w.step('Wendy has the manuscript', W, 'pick_up', 210, 0, lambda: 210 in w.inv(W))
    w.tp(W, 27, 20, 60)
    w.step('manuscript is rewritten', W, 'fix', 210, 416, lambda: w.var(160) == 2, frames=500)
    w.tp(W, 9, 30, 60)
    w.step('Wendy has the sealed envelope', W, 'pick_up', 222, 0, lambda: 222 in w.inv(W))
    w.tp(W, 36, 20, 60)
    w.step('Wendy has the jar', W, 'pick_up', 132, 0, lambda: 132 in w.inv(W))
    w.tp(W, 7, 20, 60)
    w.step('faucet is running', W, 'turn_on', 88, 0, lambda: not w.st08(88))
    w.step('jar is full of water', W, 'use', 88, 132, lambda: w.var(166) == 1)
    w.step('microwave is open', W, 'open', 85, 0, lambda: w.st08(85))
    w.step('envelope is in the microwave', W, 'use', 85, 222, lambda: w.var(85) == 2)
    w.step('jar is in the microwave', W, 'use', 85, 132, lambda: w.var(85) == 6)
    w.do(W, 'turn_on', 85)
    w.until('envelope is steamed', lambda: w.var(81) == 1 and not w.running(58), limit=6000)
    w.step('microwave is open again', W, 'open', 85, 0, lambda: w.st08(85))
    w.step('Wendy has the steamed envelope', W, 'pick_up', 31, 0, lambda: 222 in w.inv(W))
    w.step('envelope is open', W, 'open', 222, 0, lambda: w.var(84) == 1)
    w.check('envelope did not rip', w.var(81) == 1)
    w.step('manuscript is in the envelope', W, 'use', 222, 210, lambda: w.var(82) == 1)
    w.tp(W, 27, 20, 60)
    w.step('address is typed on the envelope', W, 'use', 416, 222, lambda: w.var(104) == 1, frames=400)
    w.tp(W, 1, 45, 60)
    w.step('Wendy has the stamps', W, 'pick_up', 165, 0, lambda: 165 in w.inv(W))
    w.step('stamps are on the envelope', W, 'use', 165, 222, lambda: w.var(83) == 1)
    w.step('mailbox is open', W, 'open', 276, 0, lambda: w.st08(50))
    w.step('envelope is in the mailbox', W, 'use', 276, 222, lambda: w.st08(58))
    w.step('mailbox is closed', W, 'close', 276, 0, lambda: not w.st08(50))
    w.step('flag is up', W, 'pull', 51, 0, lambda: w.st08(51))
    w.shot(W, 'contract_mailbox')
    w.do(W, 'walk_to', 257, frames=300)
    print(w.state(W))
    w.check('mail is on its way', w.running(105))
    w.until('the contract has arrived', lambda: not w.running(105) and w.st08(60), limit=200000, step=200)
    w.check('the publisher liked it', w.var(101) == 1)
    w.idle(W)

    w.tp(W, 1, 45, 60)
    w.do(W, 'open', 276)
    w.step('Wendy has the contract', W, 'pick_up', 60, 0, lambda: 60 in w.inv(W))

    w.tp(W, 30, 60, 60)
    w.do(W, 'open', 170)
    w.do(W, 'pick_up', 269, frames=100)
    s = w.state(W)
    w.check('Wendy wears the radiation suit and still has the contract', s['kid'] == 8 and 60 in s['inv'])
    w.tp(W, 51, 36, 56)
    w.shot(W, 'contract_room51')
    w.start(W, 'give', 60, METEOR)
    w.until('the winning ending starts', lambda: w.running(63), limit=30000)
    w.check('win ending (script 63) is running', True)
    w.wait(600)
    w.shot(W, 'contract_end_wendy')
    w.shot(D, 'contract_end_dave')
    try:
        w.wait(60000)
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
            w.shot(kid, 'contract_fail_%d' % kid)
    except BaseException:
        pass
    sys.exit(1)
finally:
    w.close()
