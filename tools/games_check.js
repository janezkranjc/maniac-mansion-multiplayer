'use strict';

// Several games side by side, and several players on one kid.
// Usage: node games_check.js [host:port]
// Expects a server started with MAX_GAMES=3 EMPTY_GAME_SECONDS=8.

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8091';
let failed = 0;

function report(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
}

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// A pretend browser that remembers what it was told.
function client(query) {
  return new Promise((resolve) => {
    const ws = new WebSocket(`ws://${target}/ws${query || '?hub=1'}`);
    const c = { ws, msgs: [], frames: 0, lobbyFrames: 0, last: {} };
    ws.on('message', (data, isBinary) => {
      if (isBinary) {
        if (data[0] === 1) c.frames++;
        if (data[0] === 3) c.lobbyFrames++;
        return;
      }
      const m = JSON.parse(data.toString());
      c.msgs.push(m);
      c.last[m.type] = m;
    });
    ws.on('open', () => resolve(c));
    ws.on('error', () => resolve(c));
    c.send = (obj) => ws.send(JSON.stringify(obj));
    c.until = async (test, ms = 8000) => {
      const end = Date.now() + ms;
      while (Date.now() < end) {
        if (test()) return true;
        await wait(50);
      }
      return false;
    };
    c.count = (type) => c.msgs.filter((m) => m.type === type).length;
  });
}

(async () => {
  const a = await client();
  await a.until(() => a.last.games);
  const first = a.last.games;
  report('a visitor gets the list of games', !!first && first.games.length === 1, first && JSON.stringify(first.games.map((g) => g.name)));
  const main = first.games[0];
  report('the standing game is one player per kid', main && main.dupes === false && main.max === 7);

  // --- A second game, with several players per kid
  a.send({ type: 'create', name: '  <b>Twins</b>\u0000 @ house  ', dupes: true });
  await a.until(() => a.last.entered);
  const twins = a.last.entered && a.last.entered.game;
  report('creating a game puts you in it', !!twins && twins.dupes === true, twins && `"${twins.name}" max ${twins.max}`);
  report('its name is cleaned up', twins && twins.name === '<b>Twins</b> house');
  await a.until(() => a.last.lobby && a.last.lobby.ready, 15000);
  report('the new world comes up', !!(a.last.lobby && a.last.lobby.ready) && a.lobbyFrames > 0);

  const b = await client();
  await b.until(() => b.last.games && b.last.games.games.length === 2);
  report('others see both games', !!b.last.games && b.last.games.games.length === 2);
  b.send({ type: 'enter', game: twins.id });
  await b.until(() => b.last.lobby && b.last.lobby.ready);

  a.send({ type: 'join', kid: 5 });
  await a.until(() => a.last.joined);
  b.send({ type: 'join', kid: 5 });
  await b.until(() => b.last.joined || b.last.rejected);
  report('two players are Bernard in the same game', !!a.last.joined && !!b.last.joined && a.last.joined.kid === 5 && b.last.joined.kid === 5);
  await wait(1500);
  report('both get pictures', a.frames > 0 && b.frames > 0, `${a.frames} and ${b.frames} frames`);

  // --- Meanwhile in the standing game: its own world, one Bernard only
  const c = await client();
  await c.until(() => c.last.games);
  c.send({ type: 'enter', game: main.id });
  await c.until(() => c.last.lobby && c.last.lobby.ready);
  const bernard = c.last.lobby.kids.find((k) => k.id === 5);
  report('Bernard is free in the other game', bernard && !bernard.taken && bernard.playing === 0);
  c.send({ type: 'join', kid: 5 });
  await c.until(() => c.last.joined);
  const d = await client('?direct');   // the old address goes straight to the standing game
  await d.until(() => d.last.lobby && d.last.lobby.ready);
  report('the plain address lands in the standing game', d.last.entered && d.last.entered.game.id === main.id);
  d.send({ type: 'join', kid: 5 });
  await d.until(() => d.last.rejected || d.last.joined);
  report('there a taken kid is refused', !!d.last.rejected && !d.last.joined);

  const e = await client();
  await e.until(() => e.last.games);
  await wait(300);
  const list = e.last.games.games;
  const counts = Object.fromEntries(list.map((g) => [g.id, g.players]));
  report('the list shows who is playing where', counts[twins.id] === 2 && counts[main.id] === 1, JSON.stringify(list.map((g) => `${g.name}: ${g.players}/${g.max}`)));

  // --- Limits
  e.send({ type: 'enter', game: 'nope' });
  await e.until(() => e.last.error);
  report('entering a game that is not there fails politely', !!e.last.error);
  e.send({ type: 'create', name: 'Third', dupes: false });
  await e.until(() => e.last.entered);
  report('a third game can be made', !!e.last.entered);
  d.send({ type: 'games' });
  await d.until(() => d.last.games && d.last.games.games.length === 3);
  report('then the server says it is full', d.last.games && d.last.games.canCreate === false);
  d.send({ type: 'create', name: 'Fourth', dupes: false });
  await d.until(() => d.count('error') > 0);
  report('a fourth game is refused', d.count('error') === 1 && !d.msgs.some((m) => m.type === 'entered' && m.game.name === 'Fourth'));
  e.last.error = null;
  e.send({ type: 'create', name: 'Again', dupes: false });
  await e.until(() => e.last.error);
  report('one visitor cannot start games in quick succession', !!e.last.error);

  // --- Leaving
  a.send({ type: 'games' });   // back to the list: gives the kid up
  await wait(500);
  d.send({ type: 'games' });
  await d.until(() => d.last.games.games.find((g) => g.id === twins.id).players === 1);
  report('going back to the list frees your kid', d.last.games.games.find((g) => g.id === twins.id).players === 1);
  b.ws.close();
  e.send({ type: 'games' });
  const gone = await d.until(() => d.last.games.games.length === 1, 30000);
  report('games nobody is in are closed; the standing one stays', gone && d.last.games.games[0].id === main.id,
    JSON.stringify(d.last.games.games.map((g) => g.name)));
  report('the player in the standing game was not disturbed', c.ws.readyState === 1 && !c.last.kicked && c.frames > 0);

  for (const x of [a, b, c, d, e]) x.ws.close();
  await wait(200);
  console.log(failed ? `${failed} check(s) failed` : 'all checks passed');
  process.exit(failed ? 1 : 0);
})();
