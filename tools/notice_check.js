'use strict';

// Players in a game are told who joins and who leaves.
// Usage: node notice_check.js [host:port]

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8094';
let failed = 0;
const report = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function client(query) {
  return new Promise((resolve) => {
    const ws = new WebSocket(`ws://${target}/ws${query}`);
    const c = { ws, msgs: [] };
    ws.on('message', (data, isBinary) => {
      if (!isBinary) c.msgs.push(JSON.parse(data.toString()));
    });
    ws.on('open', () => resolve(c));
    c.send = (obj) => ws.send(JSON.stringify(obj));
    c.has = (test) => c.msgs.some(test);
    c.until = async (test, ms = 15000) => {
      const end = Date.now() + ms;
      while (Date.now() < end) {
        if (c.has(test)) return true;
        await wait(50);
      }
      return false;
    };
    c.notices = () => c.msgs.filter((m) => m.type === 'notice').map((m) => `${m.event}:${m.kid}`).join(' ');
  });
}

const notice = (event, kid) => (m) => m.type === 'notice' && m.event === event && m.kid === kid;

(async () => {
  // Two in the standing game (one playing, one still choosing), one elsewhere.
  const a = await client('?direct');
  const b = await client('?direct');
  const watcher = await client('?direct');
  const other = await client('?hub=1');
  await a.until((m) => m.type === 'lobby' && m.ready, 60000);
  other.send({ type: 'create', name: 'Elsewhere', dupes: false });
  await other.until((m) => m.type === 'entered');

  a.send({ type: 'join', kid: 3 });
  report('the first player gets in', await a.until((m) => m.type === 'joined'));
  report('somebody choosing a kid is told who joined', await watcher.until(notice('joined', 3)), watcher.notices());

  b.send({ type: 'join', kid: 4 });
  await b.until((m) => m.type === 'joined');
  report('a player is told who joined', await a.until(notice('joined', 4)), a.notices());
  await wait(300);
  report('nobody is told about themselves', !b.has(notice('joined', 4)) && !a.has(notice('joined', 3)));

  b.send({ type: 'leave' });
  report('a player is told who left', await a.until(notice('left', 4)), a.notices());
  await wait(300);
  report('the one who left is not told', !b.has(notice('left', 4)));

  await wait(1600); // the server does not take joins in quick succession
  b.send({ type: 'join', kid: 5 });
  await a.until(notice('joined', 5));
  b.ws.close();
  report('closing the page counts as leaving', await a.until(notice('left', 5)), a.notices());
  report('the one still choosing heard all of it', watcher.notices() === 'joined:3 joined:4 left:4 joined:5 left:5', watcher.notices());
  report('people in another game hear none of it', !other.has((m) => m.type === 'notice'));

  // Several players on one kid are told apart by a number.
  const twins = await client('?hub=1');
  twins.send({ type: 'create', name: 'Twins', dupes: true });
  await twins.until((m) => m.type === 'lobby' && m.ready, 60000);
  const t2 = await client('?hub=1');
  const t3 = await client('?hub=1');
  const id = twins.msgs.find((m) => m.type === 'entered').game.id;
  for (const c of [t2, t3]) c.send({ type: 'enter', game: id });
  await t3.until((m) => m.type === 'lobby' && m.ready);
  const named = (event, name) => (m) => m.type === 'notice' && m.event === event && m.name === name;
  const joinedAs = (c) => (c.msgs.find((m) => m.type === 'joined') || {}).name;
  for (const c of [twins, t2, t3]) {
    c.send({ type: 'join', kid: 5 });
    await c.until((m) => m.type === 'joined');
  }
  report('three on one kid are Bernard, Bernard 2 and Bernard 3',
    joinedAs(twins) === 'Bernard' && joinedAs(t2) === 'Bernard 2' && joinedAs(t3) === 'Bernard 3',
    [twins, t2, t3].map(joinedAs).join(', '));
  report('the others are told by that name', await twins.until(named('joined', 'Bernard 2')) && await twins.until(named('joined', 'Bernard 3')));
  t2.send({ type: 'leave' });
  report('and who left', await twins.until(named('left', 'Bernard 2')) && await t3.until(named('left', 'Bernard 2')));
  await wait(1600);
  t2.msgs.length = 0;
  t2.send({ type: 'join', kid: 5 });
  await t2.until((m) => m.type === 'joined');
  report('a free number is used again', joinedAs(t2) === 'Bernard 2', joinedAs(t2));

  for (const c of [a, watcher, other, twins, t2, t3]) c.ws.close();
  console.log(failed ? `${failed} FAILED` : 'all passed');
  process.exit(failed ? 1 : 0);
})();
