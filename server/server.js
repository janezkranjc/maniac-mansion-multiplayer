'use strict';

// Web front end for the shared-world engine.
//
// The engine process simulates one world for everybody. It takes commands on
// its stdin and writes frames and events to file descriptor 3. This server
// owns that process, serves the browser client and relays between the two.

const http = require('http');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { WebSocketServer } = require('ws');

const ROOT = path.resolve(__dirname, '..');
const PORT = Number(process.env.PORT || 8080);
// Listens on this machine only unless told otherwise; put a TLS-terminating
// reverse proxy in front, or set HOST=0.0.0.0 to expose it directly.
const HOST = process.env.HOST || '127.0.0.1';
// Extra origins allowed to open the WebSocket (comma separated, e.g.
// "https://play.example.org"). The page's own host is always allowed.
const ALLOWED_ORIGINS = (process.env.ALLOWED_ORIGINS || '').split(',').map((o) => o.trim().toLowerCase()).filter(Boolean);
// Set to 1 when behind a reverse proxy that sets X-Forwarded-For, so that
// per-address limits see the visitor and not the proxy.
const TRUST_PROXY = process.env.TRUST_PROXY === '1';
const MAX_CONNECTIONS = Number(process.env.MAX_CONNECTIONS || 64);
const MAX_CONNECTIONS_PER_IP = Number(process.env.MAX_CONNECTIONS_PER_IP || 8);
// A player who does nothing for this long gives their kid back.
const IDLE_KICK_MS = Number(process.env.IDLE_KICK_MINUTES || 10) * 60 * 1000;

// Per connection limits on what a browser may send.
const MSG_BURST = 120;          // messages allowed in a burst
const MSG_PER_SECOND = 60;      // sustained rate (the client sends ~20 mouse updates a second)
const JOIN_INTERVAL_MS = 1500;  // between two joins
const SAY_INTERVAL_MS = 1500;   // between two spoken lines
const ENGINE_BACKLOG = 64 * 1024; // input is dropped while the engine is this far behind
const MAX_ENGINE_MESSAGE = 1 << 20;
const ENGINE = process.env.MANSION_ENGINE || path.join(ROOT, 'build', 'scummvm');
const ENGINE_CWD = path.dirname(ENGINE);
const ENGINE_CONFIG = process.env.MANSION_CONFIG || path.join(ENGINE_CWD, 'scummvm.ini');
const PUBLIC = path.join(__dirname, 'public');

const MAX_PLAYERS = 7;
const WIDTH = 320;
const HEIGHT = 200;
const FRAME_BYTES = WIDTH * HEIGHT;
const MAX_SAY = 160;

const KIDS = [
  { id: 3, name: 'Dave' },
  { id: 1, name: 'Syd' },
  { id: 2, name: 'Razor' },
  { id: 4, name: 'Michael' },
  { id: 5, name: 'Bernard' },
  { id: 6, name: 'Wendy' },
  { id: 7, name: 'Jeff' },
];

// Server -> browser message types (first byte of a binary message).
const MSG_FRAME = 1;
const MSG_PALETTE = 2;
const MSG_LOBBY = 3;
const MSG_AUDIO = 4;
const LOBBY_FRAME = 255;

// Keys the browser may send on to the game: full stop and letters.
// (No escape: cutscenes are watched by everybody and cannot be skipped.)
function keyAllowed(code) {
  return code === 46 || (code >= 97 && code <= 122);
}

// ---------------------------------------------------------------------------
// Engine process
// ---------------------------------------------------------------------------

let engine = null;
let engineReady = false;
let palette = null;
let lobbyFrame = null; // the game's kid selection screen, as drawn by the engine
let portraits = [];    // where each kid's portrait is on that screen
const deadKids = new Set(); // kids that died in the current world
let shuttingDown = false;

// Player slots: index is the engine's player number.
const slots = new Array(MAX_PLAYERS).fill(null);
const clients = new Set();

function startEngine() {
  engineReady = false;
  palette = null;
  lobbyFrame = null;
  portraits = [];
  deadKids.clear();
  log('starting engine');
  engine = spawn(ENGINE, ['-c', ENGINE_CONFIG, 'maniac'], {
    cwd: ENGINE_CWD,
    env: engineEnv(),
    stdio: ['pipe', 'ignore', 'inherit', 'pipe'],
  });
  const child = engine;
  child.on('error', (err) => {
    log(`engine could not be started: ${err.message}`);
    if (engine === child) {
      engine = null;
      if (!shuttingDown) setTimeout(startEngine, 5000);
    }
  });
  if (!child.stdio[3]) return;
  child.stdio[3].on('error', () => {});

  let pending = Buffer.alloc(0);
  engine.stdio[3].on('data', (chunk) => {
    pending = pending.length ? Buffer.concat([pending, chunk]) : chunk;
    let pos = 0;
    while (pending.length - pos >= 4) {
      const len = pending.readUInt32LE(pos);
      if (len === 0 || len > MAX_ENGINE_MESSAGE) {
        log('engine stream out of sync; restarting the engine');
        child.kill('SIGKILL');
        return;
      }
      if (pending.length - pos - 4 < len) break;
      onEngineMessage(pending.subarray(pos + 4, pos + 4 + len));
      pos += 4 + len;
    }
    pending = pos ? Buffer.from(pending.subarray(pos)) : pending;
  });

  engine.stdin.on('error', () => {});
  engine.on('exit', (code, signal) => {
    log(`engine exited (code ${code}, signal ${signal})`);
    if (engine !== child) return;
    engine = null;
    engineReady = false;
    // The world is gone: everybody goes back to the lobby of a new one.
    for (let i = 0; i < MAX_PLAYERS; i++) {
      if (slots[i]) {
        slots[i].player = -1;
        slots[i].joined = false;
        slots[i].prev = null;
        sendJson(slots[i], { type: 'kicked', reason: 'The world was restarted.' });
        slots[i] = null;
      }
    }
    broadcastLobby();
    if (!shuttingDown) setTimeout(startEngine, 1000);
  });
}

// The engine gets a minimal environment: nothing of the server's own
// (secrets, and above all the switches that turn on its testing commands).
function engineEnv() {
  const env = { MANSION_MP: '1' };
  for (const k of ['PATH', 'HOME', 'LANG', 'LC_ALL', 'TMPDIR', 'TZ']) {
    if (process.env[k] !== undefined) env[k] = process.env[k];
  }
  return env;
}

// Input that only matters now (mouse, keys) is dropped when the engine is
// not keeping up; joins and leaves always go through.
function engineWrite(buf, droppable) {
  if (!engine || !engine.stdin.writable) return;
  if (droppable && engine.stdin.writableLength > ENGINE_BACKLOG) return;
  engine.stdin.write(buf);
}

function onEngineMessage(msg) {
  const type = msg[0];
  if (type === 0x45) { // 'E' event
    let ev;
    try {
      ev = JSON.parse(msg.subarray(1).toString('utf8'));
    } catch (e) {
      return;
    }
    onEngineEvent(ev);
  } else if (type === 0x50) { // 'P' palette
    palette = Buffer.concat([Buffer.from([MSG_PALETTE]), msg.subarray(1)]);
    for (const c of clients) sendBinary(c, palette);
  } else if (type === 0x46 && msg[1] === LOBBY_FRAME) {
    if (msg.length < 5 + FRAME_BYTES) return;
    lobbyFrame = Buffer.concat([Buffer.from([MSG_LOBBY]), msg.subarray(5, 5 + FRAME_BYTES)]);
    for (const c of clients) {
      if (!c.joined) sendBinary(c, lobbyFrame);
    }
  } else if (type === 0x46) { // 'F' frame
    const c = slots[msg[1]];
    if (c && c.joined && msg.length >= 5 + FRAME_BYTES) sendFrame(c, msg[2], msg[3], msg.subarray(5, 5 + FRAME_BYTES));
  } else if (type === 0x41) { // 'A' audio: [room][rate u16] + 16 bit mono samples
    if (msg.length < 6) return;
    const room = msg[1];
    const out = Buffer.concat([Buffer.from([MSG_AUDIO, msg[2], msg[3], 0]), msg.subarray(4)]);
    // A sound is heard by the players looking at the room it was made in;
    // room 0 means everybody (cutscenes).
    for (const c of slots) {
      if (!c || !c.joined || (room && c.room !== room)) continue;
      if (c.ws.bufferedAmount > 256 * 1024) continue;
      sendBinary(c, out);
    }
  }
}

function onEngineEvent(ev) {
  if (ev.ev === 'ready') {
    log('world ready');
    engineReady = true;
    portraits = Array.isArray(ev.portraits) ? ev.portraits : [];
    broadcastLobby();
  } else if (ev.ev === 'joined') {
    const c = slots[ev.player];
    if (!c || c.kid !== ev.kid) return;
    c.joined = true;
    c.lastInput = Date.now();
    c.prev = null;
    sendJson(c, { type: 'joined', kid: ev.kid });
    if (palette) sendBinary(c, palette);
    broadcastLobby();
  } else if (ev.ev === 'rejected') {
    const c = slots[ev.player];
    if (!c) return;
    slots[ev.player] = null;
    c.player = -1;
    sendJson(c, { type: 'rejected' });
    broadcastLobby();
  } else if (ev.ev === 'died') {
    const c = slots[ev.player];
    if (c && c.kid === ev.kid) {
      slots[ev.player] = null;
      c.player = -1;
      c.joined = false;
      c.prev = null;
      sendJson(c, { type: 'kicked', reason: 'Your kid died. Pick a kid to keep playing.' });
      sendLobby(c);
    }
    broadcastLobby();
  } else if (ev.ev === 'talk') {
    // The player clicked "Talk": ask their browser for a line to say.
    const c = slots[ev.player];
    if (c && c.joined) sendJson(c, { type: 'talk' });
  } else if (ev.ev === 'reset') {
    log('world reset requested by the game');
  }
}

// ---------------------------------------------------------------------------
// Frames
// ---------------------------------------------------------------------------

// A frame goes out as a list of changed runs relative to the previous frame
// the same client received: [skip u16][count u16][count bytes] ...
function sendFrame(c, cursor, room, frame) {
  c.room = room;
  // Don't queue frames up for a slow connection; it will catch up with the
  // next one, since deltas are always taken against what was actually sent.
  if (c.ws.bufferedAmount > 256 * 1024) return;

  const prev = c.prev;
  const out = Buffer.allocUnsafe(4 + FRAME_BYTES + (FRAME_BYTES >> 3) + 16);
  out[0] = MSG_FRAME;
  out[1] = cursor;
  out[2] = room;
  out[3] = prev ? 0 : 1; // 1 = key frame
  let o = 4;

  if (!prev) {
    let pos = 0;
    while (pos < FRAME_BYTES) {
      const n = Math.min(0xFFFF, FRAME_BYTES - pos);
      out.writeUInt16LE(0, o);
      out.writeUInt16LE(n, o + 2);
      frame.copy(out, o + 4, pos, pos + n);
      o += 4 + n;
      pos += n;
    }
  } else {
    let pos = 0;
    let last = 0;
    while (pos < FRAME_BYTES) {
      if (frame[pos] === prev[pos]) {
        pos++;
        continue;
      }
      // Extend the run over short unchanged gaps; a run header costs 4 bytes.
      let end = pos + 1;
      let same = 0;
      while (end < FRAME_BYTES && same < 8 && end - pos < 0xFFFF) {
        if (frame[end] === prev[end]) same++;
        else same = 0;
        end++;
      }
      end -= same;
      let skip = pos - last;
      while (skip > 0xFFFF) {
        out.writeUInt16LE(0xFFFF, o);
        out.writeUInt16LE(0, o + 2);
        o += 4;
        skip -= 0xFFFF;
      }
      out.writeUInt16LE(skip, o);
      out.writeUInt16LE(end - pos, o + 2);
      frame.copy(out, o + 4, pos, end);
      o += 4 + (end - pos);
      pos = last = end;
    }
    if (o === 4 && c.lastCursor === cursor) return; // nothing changed
  }

  c.prev = Buffer.from(frame);
  c.lastCursor = cursor;
  sendBinary(c, out.subarray(0, o));
}

// ---------------------------------------------------------------------------
// Browser clients
// ---------------------------------------------------------------------------

function sendJson(c, obj) {
  if (c.ws.readyState === 1) c.ws.send(JSON.stringify(obj));
}

function sendBinary(c, buf) {
  if (c.ws.readyState === 1) c.ws.send(buf, { binary: true });
}

function lobbyState() {
  const taken = new Set();
  for (const c of slots) if (c) taken.add(c.kid);
  return {
    type: 'lobby',
    ready: engineReady,
    kids: KIDS.map((k) => ({
      id: k.id,
      name: k.name,
      taken: taken.has(k.id) || deadKids.has(k.id),
      dead: deadKids.has(k.id),
      rect: portraits.find((p) => p.kid === k.id) || null,
    })),
  };
}

function sendLobby(c) {
  sendJson(c, lobbyState());
  if (palette) sendBinary(c, palette);
  if (lobbyFrame) sendBinary(c, lobbyFrame);
}

function broadcastLobby() {
  const state = lobbyState();
  for (const c of clients) {
    if (!c.joined) sendJson(c, state);
  }
}

function leave(c) {
  if (c.player < 0) return;
  const player = c.player;
  slots[player] = null;
  c.player = -1;
  c.joined = false;
  c.prev = null;
  engineWrite(Buffer.from([0x4C, player])); // 'L'
  broadcastLobby();
}

function onClientJson(c, msg) {
  if (!msg || typeof msg !== 'object') return;
  const now = Date.now();
  if (msg.type === 'join') {
    if (!engineReady || c.player >= 0) return;
    if (now - c.lastJoin < JOIN_INTERVAL_MS) {
      sendJson(c, { type: 'rejected' });
      return;
    }
    c.lastJoin = now;
    const kid = KIDS.find((k) => k.id === msg.kid);
    if (!kid) return;
    if (deadKids.has(kid.id) || slots.some((s) => s && s.kid === kid.id)) {
      sendJson(c, { type: 'rejected' });
      return;
    }
    const player = slots.indexOf(null);
    if (player < 0) {
      sendJson(c, { type: 'rejected' });
      return;
    }
    slots[player] = c;
    c.player = player;
    c.kid = kid.id;
    c.joined = false;
    c.lastInput = now;
    engineWrite(Buffer.from([0x4A, player, kid.id])); // 'J'
    broadcastLobby();
  } else if (msg.type === 'say') {
    if (c.player < 0 || !c.joined || typeof msg.text !== 'string') return;
    if (now - c.lastSay < SAY_INTERVAL_MS) return;
    c.lastSay = now;
    c.lastInput = now;
    // Plain printable ASCII only; the engine wraps it into rows and pages.
    const text = msg.text.slice(0, 4 * MAX_SAY).replace(/[^\x20-\x7E]/g, ' ').replace(/@/g, ' ').replace(/\s+/g, ' ').trim().slice(0, MAX_SAY);
    if (!text) return;
    const bytes = Buffer.from(text, 'latin1');
    engineWrite(Buffer.concat([Buffer.from([0x54, c.player, bytes.length]), bytes])); // 'T'
  } else if (msg.type === 'leave') {
    leave(c);
    sendLobby(c);
  }
}

// Browser -> server binary input:
//   [1][x u16][y u16][buttons u8]   mouse (buttons: 1 = left click, 2 = right click)
//   [2][key u8]                     key press
function onClientBinary(c, buf) {
  if (c.player < 0 || !c.joined) return;
  if (buf[0] === 1 && buf.length >= 6) {
    const x = Math.min(WIDTH - 1, buf.readUInt16LE(1));
    const y = Math.min(HEIGHT - 1, buf.readUInt16LE(3));
    const out = Buffer.alloc(7);
    out[0] = 0x4D; // 'M'
    out[1] = c.player;
    out.writeUInt16LE(x, 2);
    out.writeUInt16LE(y, 4);
    out[6] = buf[5] & 1; // left button only
    if (out[6]) c.lastInput = Date.now();
    engineWrite(out, !out[6]);
  } else if (buf[0] === 2 && buf.length >= 2) {
    if (!keyAllowed(buf[1])) return;
    c.lastInput = Date.now();
    engineWrite(Buffer.from([0x4B, c.player, buf[1]]), true); // 'K'
  }
}

// ---------------------------------------------------------------------------
// HTTP + WebSocket
// ---------------------------------------------------------------------------

// Only these files are served; nothing else on disk is reachable.
const STATIC = {
  '/': ['index.html', 'text/html; charset=utf-8'],
  '/index.html': ['index.html', 'text/html; charset=utf-8'],
  '/client.js': ['client.js', 'text/javascript; charset=utf-8'],
};

const SECURITY_HEADERS = {
  'Content-Security-Policy': "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self' ws: wss:; " +
    "img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
  'Referrer-Policy': 'no-referrer',
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Resource-Policy': 'same-origin',
  'Permissions-Policy': 'camera=(), microphone=(), geolocation=()',
};

const server = http.createServer((req, res) => {
  const headers = Object.assign({ 'Cache-Control': 'no-cache' }, SECURITY_HEADERS);
  if (req.method !== 'GET' && req.method !== 'HEAD') {
    res.writeHead(405, Object.assign(headers, { Allow: 'GET, HEAD', 'Content-Type': 'text/plain' })).end('Method not allowed');
    return;
  }
  const entry = STATIC[(req.url || '/').split('?')[0]];
  if (!entry) {
    res.writeHead(404, Object.assign(headers, { 'Content-Type': 'text/plain' })).end('Not found');
    return;
  }
  fs.readFile(path.join(PUBLIC, entry[0]), (err, data) => {
    if (err) {
      res.writeHead(404, Object.assign(headers, { 'Content-Type': 'text/plain' })).end('Not found');
      return;
    }
    res.writeHead(200, Object.assign(headers, { 'Content-Type': entry[1] }));
    res.end(req.method === 'HEAD' ? undefined : data);
  });
});
// Don't let slow or idle HTTP connections pile up.
server.headersTimeout = 10 * 1000;
server.requestTimeout = 15 * 1000;
server.keepAliveTimeout = 5 * 1000;
server.maxHeadersCount = 50;
server.on('clientError', (err, socket) => {
  if (socket.writable) socket.end('HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n');
});

const perIp = new Map(); // address -> open WebSocket connections

function clientAddress(req) {
  if (TRUST_PROXY) {
    const fwd = String(req.headers['x-forwarded-for'] || '').split(',').map((p) => p.trim()).filter(Boolean);
    // The last entry is the one our own proxy added.
    if (fwd.length) return fwd[fwd.length - 1];
  }
  return req.socket.remoteAddress || 'unknown';
}

// A browser on another site must not be able to drive this server through
// its visitor: the page that opens the socket has to be ours.
function originAllowed(req) {
  const origin = req.headers.origin;
  if (!origin) return true; // not a browser
  let host;
  try {
    host = new URL(origin).host.toLowerCase();
  } catch (e) {
    return false;
  }
  if (host === String(req.headers.host || '').toLowerCase()) return true;
  return ALLOWED_ORIGINS.includes(origin.toLowerCase());
}

const wss = new WebSocketServer({
  server,
  path: '/ws',
  maxPayload: 1024,
  perMessageDeflate: { threshold: 256, concurrencyLimit: 4 },
  verifyClient: (info, done) => {
    if (!originAllowed(info.req)) return done(false, 403, 'Forbidden');
    if (clients.size >= MAX_CONNECTIONS) return done(false, 503, 'Server full');
    if ((perIp.get(clientAddress(info.req)) || 0) >= MAX_CONNECTIONS_PER_IP) return done(false, 429, 'Too many connections');
    done(true);
  },
});

wss.on('connection', (ws, req) => {
  const ip = clientAddress(req);
  const now = Date.now();
  const c = {
    ws, ip, player: -1, kid: 0, joined: false, prev: null, lastCursor: -1, room: 0,
    tokens: MSG_BURST, tokenTime: now, lastJoin: 0, lastSay: 0, lastInput: now, alive: true,
  };
  clients.add(c);
  perIp.set(ip, (perIp.get(ip) || 0) + 1);
  sendLobby(c);

  ws.on('message', (data, isBinary) => {
    // Token bucket: a client that floods is disconnected.
    const t = Date.now();
    c.tokens = Math.min(MSG_BURST, c.tokens + ((t - c.tokenTime) / 1000) * MSG_PER_SECOND);
    c.tokenTime = t;
    if (c.tokens < 1) {
      // Tell them why, then cut the connection rather than wait for a
      // polite close from somebody who is flooding us.
      if (!c.flooded) {
        c.flooded = true;
        log(`closing ${ip}: too many messages`);
        ws.close(1008, 'Too many messages');
        setTimeout(() => ws.terminate(), 1000).unref();
      }
      return;
    }
    c.tokens -= 1;
    try {
      if (isBinary) onClientBinary(c, data);
      else onClientJson(c, JSON.parse(data.toString('utf8')));
    } catch (e) {
      // Malformed input from a client is simply dropped.
    }
  });
  ws.on('pong', () => {
    c.alive = true;
  });
  ws.on('close', () => {
    leave(c);
    clients.delete(c);
    const n = (perIp.get(ip) || 1) - 1;
    if (n > 0) perIp.set(ip, n);
    else perIp.delete(ip);
  });
  ws.on('error', () => {});
});

// Housekeeping: drop connections that went away without saying so, and take
// kids back from players who have stopped playing.
const housekeeping = setInterval(() => {
  const now = Date.now();
  for (const c of clients) {
    if (!c.alive) {
      c.ws.terminate();
      continue;
    }
    c.alive = false;
    if (c.ws.readyState === 1) c.ws.ping();
    if (c.player >= 0 && now - c.lastInput > IDLE_KICK_MS) {
      leave(c);
      sendJson(c, { type: 'kicked', reason: 'You were away for a while, so your kid is free again.' });
      sendLobby(c);
    }
  }
}, 30 * 1000);
housekeeping.unref();

function log(msg) {
  console.log(`[mansion] ${msg}`);
}

function shutdown() {
  shuttingDown = true;
  if (engine) engine.kill();
  process.exit(0);
}
process.on('SIGINT', shutdown);
process.on('SIGTERM', shutdown);

server.listen(PORT, HOST, () => {
  log(`listening on http://${HOST}:${PORT}`);
  startEngine();
});
