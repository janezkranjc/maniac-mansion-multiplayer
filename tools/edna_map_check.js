'use strict';

// Edna mode through the server: Nurse Edna is offered in the lobby (with a
// face to click), and the map keeps the two sides apart. The kids do not
// see Edna or the rooms only she has been in; Edna sees only herself and
// her own rooms.
//
// Usage: node edna_map_check.js [host:port]   (needs a running server)

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8093';
const EDNA = 10;
const DAVE = 3;
let failed = 0;
function report(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail && !ok ? ' — ' + detail : ''}`);
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function client() {
  const ws = new WebSocket(`ws://${target}/ws?hub=1`, { headers: { Origin: `http://${target}` } });
  const c = { ws, msgs: [], maps: [] };
  ws.on('message', (d, bin) => {
    if (bin) return;
    const m = JSON.parse(d.toString());
    c.msgs.push(m);
    if (m.type === 'map') c.maps.push(m);
  });
  c.open = new Promise((r) => ws.on('open', r));
  c.send = (m) => ws.send(JSON.stringify(m));
  c.until = async (pred, ms = 15000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const m = c.msgs.find(pred);
      if (m) return m;
      await wait(100);
    }
    return null;
  };
  return c;
}

(async () => {
  const a = client();
  await a.open;
  a.send({ type: 'create', name: 'Edna map check', dupes: false, edna: true });
  const lobby = await a.until((m) => m.type === 'lobby' && m.ready && m.game && m.game.edna);
  const edna = lobby && lobby.kids.find((k) => k.id === EDNA);
  report('an Edna mode game offers Nurse Edna', !!edna);
  report('her face on the selection screen can be clicked', !!(edna && edna.rect && edna.rect.y > 140), JSON.stringify(edna));
  const gameId = lobby && lobby.game.id;

  a.send({ type: 'join', kid: DAVE });
  report('a kid joins', !!(await a.until((m) => m.type === 'joined')));

  const b = client();
  await b.open;
  b.send({ type: 'enter', game: gameId });
  await b.until((m) => m.type === 'lobby' && m.ready);
  b.send({ type: 'join', kid: EDNA });
  report('another player joins as Edna', !!(await b.until((m) => m.type === 'joined' && m.kid === EDNA)));
  await wait(1500);

  const kidsMap = a.maps[a.maps.length - 1];
  const ednaMap = b.maps[b.maps.length - 1];
  report("the kids' map does not show Edna", kidsMap && kidsMap.kids.every((k) => k.kid !== EDNA) && kidsMap.kids.some((k) => k.you), JSON.stringify(kidsMap));
  report("nor the kitchen, where only she has been", kidsMap && !kidsMap.visited.includes(7), JSON.stringify(kidsMap));
  report("Edna's map shows only her", ednaMap && ednaMap.kids.length === 1 && ednaMap.kids[0].you, JSON.stringify(ednaMap));
  report("and only where she has been", ednaMap && ednaMap.visited.includes(7) && !ednaMap.visited.includes(44), JSON.stringify(ednaMap));

  console.log(failed ? 'FAILED' : 'all checks passed');
  process.exit(failed ? 1 : 0);
})();
