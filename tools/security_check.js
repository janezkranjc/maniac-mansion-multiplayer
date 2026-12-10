'use strict';

// Pokes at a running server the way an unfriendly visitor would and reports
// what it does. Usage: node security_check.js [host:port]

const http = require('http');
const net = require('net');
const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || 'localhost:8080';
const [host, port] = target.split(':');
let failed = 0;

function report(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
}

function raw(requestLine) {
  return new Promise((resolve) => {
    const s = net.connect(Number(port), host, () => s.write(`${requestLine}\r\nHost: ${target}\r\nConnection: close\r\n\r\n`));
    let data = '';
    s.on('data', (d) => { data += d; });
    s.on('close', () => resolve(data));
    s.on('error', () => resolve(data));
    setTimeout(() => s.destroy(), 3000);
  });
}

function status(text) {
  const m = /^HTTP\/1\.1 (\d+)/.exec(text);
  return m ? Number(m[1]) : 0;
}

function open(headers) {
  return new Promise((resolve) => {
    const ws = new WebSocket(`ws://${target}/ws`, { headers });
    ws.on('open', () => resolve({ ws, code: 101 }));
    ws.on('unexpected-response', (req, res) => resolve({ ws: null, code: res.statusCode }));
    ws.on('error', () => resolve({ ws: null, code: 0 }));
  });
}

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function alive() {
  return new Promise((resolve) => {
    http.get(`http://${target}/`, (res) => { res.resume(); resolve(res.statusCode === 200); }).on('error', () => resolve(false));
  });
}

(async () => {
  // --- HTTP
  const index = await raw('GET / HTTP/1.1');
  report('index page is served', status(index) === 200);
  for (const h of ['content-security-policy', 'x-content-type-options', 'x-frame-options', 'referrer-policy']) {
    report(`header ${h}`, new RegExp(`^${h}:`, 'im').test(index));
  }
  const bad = [
    ['malformed percent escape', 'GET /%E0%A4%A HTTP/1.1'],
    ['null byte in path', 'GET /index.html%00.js HTTP/1.1'],
    ['path traversal', 'GET /../server.js HTTP/1.1'],
    ['encoded traversal', 'GET /%2e%2e/%2e%2e/mansiond/00.LFL HTTP/1.1'],
    ['traversal to game data', 'GET /..%2f..%2fmansiond%2f01.LFL HTTP/1.1'],
    ['server source', 'GET /server.js HTTP/1.1'],
    ['package.json', 'GET /package.json HTTP/1.1'],
    ['node_modules', 'GET /node_modules/ws/package.json HTTP/1.1'],
  ];
  for (const [name, line] of bad) {
    const r = await raw(line);
    report(`${name} is refused`, [400, 403, 404].includes(status(r)), `status ${status(r)}`);
  }
  const post = await raw('POST / HTTP/1.1');
  report('POST is refused', status(post) === 405, `status ${status(post)}`);
  report('server survived the bad requests', await alive());

  // --- WebSocket origin
  const foreign = await open({ Origin: 'https://evil.example' });
  report('socket from another site is refused', foreign.code === 403, `status ${foreign.code}`);
  const same = await open({ Origin: `http://${target}` });
  report('socket from our own page is accepted', same.code === 101);
  if (same.ws) same.ws.close();
  await wait(200);

  // --- Connection limit per address
  const many = [];
  for (let i = 0; i < 12; i++) many.push(await open({}));
  const accepted = many.filter((m) => m.code === 101).length;
  report('connections per address are capped', accepted < 12 && many.some((m) => m.code === 429), `${accepted} of 12 accepted`);
  for (const m of many) if (m.ws) m.ws.close();
  await wait(300);

  // --- Malformed and oversized messages
  const a = await open({});
  let closed = null;
  a.ws.on('close', (code) => { closed = code; });
  a.ws.on('error', () => {});
  for (const junk of ['', 'null', '[]', '{"type":"join","kid":"3"}', '{"type":"join","kid":99}', '{"type":"say","text":42}',
    '{"type":"say","text":"hi"}', '{"__proto__":{"type":"join"}}', 'not json']) a.ws.send(junk);
  a.ws.send(Buffer.from([1]));
  a.ws.send(Buffer.from([2]));
  a.ws.send(Buffer.from([9, 9, 9, 9, 9, 9, 9]));
  await wait(300);
  report('malformed messages are ignored', closed === null && await alive());
  a.ws.send(Buffer.alloc(8192, 0x41));
  await wait(300);
  report('oversized message closes the connection', closed === 1009, `close code ${closed}`);

  // --- Flood
  const b = await open({});
  let floodClosed = null;
  b.ws.on('close', (code) => { floodClosed = code; });
  b.ws.on('error', () => {});
  const mouse = Buffer.from([1, 10, 0, 10, 0, 1]);
  for (let i = 0; i < 5000 && b.ws.readyState === 1; i++) b.ws.send(mouse);
  await wait(500);
  report('message flood closes the connection', floodClosed === 1008, `close code ${floodClosed}`);

  // --- Join spam and impersonation attempts
  const c = await open({});
  const seen = [];
  c.ws.on('message', (d, isBinary) => { if (!isBinary) seen.push(JSON.parse(d.toString())); });
  await wait(300);
  c.ws.send(JSON.stringify({ type: 'join', kid: 7 }));
  await wait(1200);
  c.ws.send(JSON.stringify({ type: 'join', kid: 6 })); // already playing: ignored
  c.ws.send(JSON.stringify({ type: 'leave' }));
  c.ws.send(JSON.stringify({ type: 'join', kid: 6 })); // too soon after the last join
  await wait(500);
  const joined = seen.filter((m) => m.type === 'joined').length;
  const rejected = seen.filter((m) => m.type === 'rejected').length;
  report('rapid rejoin is refused', joined === 1 && rejected === 1, `${joined} joined, ${rejected} rejected`);
  // Text with control codes and engine escapes must not disturb anything.
  await wait(1600);
  c.ws.send(JSON.stringify({ type: 'join', kid: 7 }));
  await wait(1200);
  c.ws.send(JSON.stringify({ type: 'say', text: 'hello\u0000\u0001ÿ@@@\n\r<script>alert(1)</script>' + 'x'.repeat(900) }));
  await wait(1500);
  report('server and world survived hostile text', await alive() && c.ws.readyState === 1);
  c.ws.close();
  await wait(300);

  report('server is still up at the end', await alive());
  console.log(failed ? `${failed} check(s) failed` : 'all checks passed');
  process.exit(failed ? 1 : 0);
})();
