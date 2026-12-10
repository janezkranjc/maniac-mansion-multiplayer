'use strict';

// Limits that keep one visitor from using the server up.
// Usage: node limits_check.js [host:port]
// Expects a server started with WATCH_LIMIT_SECONDS=20 and default limits.

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8096';
let failed = 0;
const report = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function client() {
  return new Promise((resolve) => {
    const ws = new WebSocket(`ws://${target}/ws?hub=1`);
    const c = { ws, msgs: [], closed: null };
    ws.on('message', (d, bin) => { if (!bin) c.msgs.push(JSON.parse(d.toString())); });
    ws.on('close', (code) => { c.closed = code; });
    ws.on('open', () => resolve(c));
    c.send = (o) => ws.send(JSON.stringify(o));
  });
}

(async () => {
  // One address, three tries at a game of their own.
  const cs = [await client(), await client(), await client()];
  for (const [i, c] of cs.entries()) c.send({ type: 'create', name: 'Mine ' + i, dupes: false });
  await wait(1500);
  const made = cs.filter((c) => c.msgs.some((m) => m.type === 'entered')).length;
  const refused = cs.filter((c) => c.msgs.some((m) => m.type === 'error')).map((c) => c.msgs.find((m) => m.type === 'error').reason);
  report('one address gets two games of its own, not three', made === 2 && refused.length === 1, `${made} made; ${refused[0] || ''}`);

  // Somebody who only watches is let go; somebody who plays is not.
  const watcher = cs[2];
  const player = cs[0];
  await player.ws.readyState;
  const ready = async () => {
    for (let i = 0; i < 200; i++) {
      if (player.msgs.some((m) => m.type === 'lobby' && m.ready)) return true;
      await wait(100);
    }
    return false;
  };
  await ready();
  player.send({ type: 'join', kid: 3 });
  // The page answers pings on its own; the limit is checked on each ping (30 s).
  await wait(65000);
  report('a watcher is disconnected after the limit', watcher.closed === 1001, String(watcher.closed));
  report('a player is not', player.ws.readyState === 1 && player.closed === null, String(player.closed));
  for (const c of cs) c.ws.close();
  console.log(failed ? `${failed} FAILED` : 'all passed');
  process.exit(failed ? 1 : 0);
})();
