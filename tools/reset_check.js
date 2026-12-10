'use strict';

// A world that was played in and then left alone starts over.
// Usage: node reset_check.js [host:port]
// Expects a server started with RESET_ABANDONED_SECONDS=10.

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8097';
let failed = 0;
const report = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  const ws = new WebSocket(`ws://${target}/ws?direct`);
  const msgs = [];
  ws.on('message', (d, bin) => { if (!bin) msgs.push(JSON.parse(d.toString())); });
  await new Promise((r) => ws.on('open', r));
  const until = async (test, ms) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (msgs.some(test)) return true;
      await wait(100);
    }
    return false;
  };
  await until((m) => m.type === 'lobby' && m.ready, 30000);

  // Nobody has played: the world is left alone.
  await wait(17000);
  report('a world nobody played in is not restarted', !msgs.some((m) => m.type === 'lobby' && !m.ready));

  ws.send(JSON.stringify({ type: 'join', kid: 3 }));
  report('a player gets in', await until((m) => m.type === 'joined', 8000));
  await wait(12000);
  report('it is not restarted while somebody plays', !msgs.some((m) => m.type === 'lobby' && !m.ready));
  ws.send(JSON.stringify({ type: 'leave' }));
  msgs.length = 0;
  report('after the player left, the world starts over', await until((m) => m.type === 'lobby' && !m.ready, 20000));
  report('and the new world is ready for players', await until((m) => m.type === 'lobby' && m.ready, 20000));
  ws.close();
  console.log(failed ? `${failed} FAILED` : 'all passed');
  process.exit(failed ? 1 : 0);
})();
