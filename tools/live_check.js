'use strict';

// Checks against a deployed server, through its TLS proxy.
// Usage: node live_check.js <host>      e.g. node live_check.js mm.example.com

const path = require('path');
const https = require('https');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const host = process.argv[2];
// Optional second argument: the address to connect to, if the name does not
// resolve to something reachable from here.
const addr = process.argv[3];
const lookup = addr ? (_h, o, cb) => (o && o.all ? cb(null, [{ address: addr, family: 4 }]) : cb(null, addr, 4)) : undefined;
let failed = 0;
const report = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function get(p, method = 'GET') {
  return new Promise((resolve) => {
    const req = https.request({ host, path: p, method, lookup }, (res) => {
      let body = '';
      res.on('data', (d) => { body += d; });
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body }));
    });
    req.on('error', (e) => resolve({ status: 0, headers: {}, body: String(e) }));
    req.end();
  });
}

function open(opts = {}) {
  return new Promise((resolve) => {
    const ws = new WebSocket(`wss://${host}/ws${opts.query || '?hub=1'}`, { headers: opts.headers || {}, origin: opts.origin, lookup });
    const c = { ws, msgs: [], status: null, closed: null };
    ws.on('message', (d, bin) => { if (!bin) c.msgs.push(JSON.parse(d.toString())); });
    ws.on('open', () => { c.status = 101; resolve(c); });
    ws.on('unexpected-response', (_req, res) => { c.status = res.statusCode; resolve(c); });
    ws.on('close', (code) => { c.closed = code; });
    ws.on('error', () => resolve(c));
  });
}

(async () => {
  const page = await get('/');
  report('the page is served over TLS', page.status === 200 && /Maniac Mansion Multiplayer/.test(page.body));
  const h = page.headers;
  report('security headers come through the proxy',
    /default-src 'none'/.test(h['content-security-policy'] || '') && h['x-frame-options'] === 'DENY' && h['x-content-type-options'] === 'nosniff');
  report('HSTS is set', !!h['strict-transport-security'], h['strict-transport-security'] || 'missing');
  report('no server software is advertised', !h['server'] && !h['x-powered-by'], h['server'] || '');

  for (const p of ['/../etc/passwd', '/%2e%2e/%2e%2e/etc/passwd', '/server.js', '/.git/config', '/.env', '/game/00.LFL', '/00.LFL', '/client.js.map']) {
    const r = await get(p);
    report(`nothing at ${p}`, r.status === 404 || r.status === 400, String(r.status));
  }
  report('POST is refused', (await get('/', 'POST')).status === 405);

  const evil = await open({ origin: 'https://evil.example' });
  report('another site cannot open the socket', evil.status === 403, String(evil.status));
  const own = await open({ origin: `https://${host}` });
  report('our own page can', own.status === 101, String(own.status));

  // A forged X-Forwarded-For must not buy extra connections: the proxy's
  // own entry is the one that counts.
  const held = [own];
  let refused = null;
  for (let i = 0; i < 12 && refused === null; i++) {
    const c = await open({ headers: { 'X-Forwarded-For': `10.9.8.${i}` } });
    if (c.status === 101) held.push(c); else refused = c.status;
  }
  report('connections per address are capped even with a forged X-Forwarded-For', refused === 429, `${held.length} opened, then ${refused}`);
  for (const c of held.slice(1)) c.ws.close();
  await wait(500);

  // Things a browser may not send.
  const c = own;
  await wait(300);
  c.ws.send('not json');
  c.ws.send(JSON.stringify({ type: 'enter', game: '../../etc' }));
  c.ws.send(JSON.stringify({ type: 'create', name: '<img src=x onerror=alert(1)>'.repeat(20), dupes: 'yes' }));
  await wait(800);
  const entered = c.msgs.find((m) => m.type === 'entered');
  report('a game name is cut down to plain text', !!entered && entered.game.name.length <= 24, entered && JSON.stringify(entered.game.name));
  c.ws.send(JSON.stringify({ type: 'join', kid: 99 }));
  c.ws.send(Buffer.from([2, 27]));           // Escape, while not playing
  c.ws.send(Buffer.from([83, 0, 1, 2, 3]));  // an engine testing command, raw
  c.ws.send(Buffer.alloc(900, 0x51));
  await wait(500);
  report('nonsense is ignored without dropping the connection', c.ws.readyState === 1);
  c.ws.send(Buffer.alloc(5000, 1));
  await wait(800);
  report('an oversized message closes the connection', c.closed === 1009 || c.ws.readyState !== 1, String(c.closed));

  const f = await open({});
  const mouse = Buffer.from([1, 10, 0, 10, 0, 0]);
  for (let i = 0; i < 4000 && f.ws.readyState === 1; i++) f.ws.send(mouse);
  await wait(2500);
  report('a flood closes the connection', f.closed === 1008, String(f.closed));

  console.log(failed ? `${failed} check(s) failed` : 'all checks passed');
  process.exit(failed ? 1 : 0);
})();
