'use strict';

// The map in a real (headless) Chrome: Tab and the Map button show it, it
// marks your kid, and it shows only the rooms the players have been in,
// with a door drawn between every two such rooms that have one.
//
// Usage: node map_check.js [host:port] [screenshot-dir]

const { spawn } = require('child_process');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8093';
const shots = process.argv[3] || path.join(__dirname, '..', 'probe');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const DEBUG_PORT = 9336;

let failed = 0;
function report(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}${detail ? ' — ' + detail : ''}`);
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function getJson(url) {
  return new Promise((resolve, reject) => {
    http.get(url, (res) => {
      let body = '';
      res.on('data', (d) => { body += d; });
      res.on('end', () => {
        try { resolve(JSON.parse(body)); } catch (e) { reject(e); }
      });
    }).on('error', reject);
  });
}

// Runs before the page: keeps hold of its connection and of the maps it is sent.
const TAP = `(() => {
  window.__maps = [];
  const Real = WebSocket;
  window.WebSocket = function (...args) {
    const ws = new Real(...args);
    window.__ws = ws;
    ws.addEventListener('message', (e) => {
      if (typeof e.data === 'string' && e.data.includes('"type":"map"')) window.__maps.push(JSON.parse(e.data));
    });
    return ws;
  };
  window.WebSocket.prototype = Real.prototype;
})();`;


// Every room on the map (as in client.js; 52 is drawn as 16).
const ALL_ROOMS = [28, 23, 12, 38, 27, 15, 21, 19, 26, 25, 24, 20, 9, 14, 11, 17, 13, 22, 18, 1, 44, 10, 3, 5, 7, 37, 36,
  6, 2, 30, 51, 16, 29, 4, 8, 31, 52];
const DOORS = 31;

(async () => {
  fs.mkdirSync(shots, { recursive: true });
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'mansion-chrome-'));
  const chrome = spawn(CHROME, [
    '--headless=new', `--remote-debugging-port=${DEBUG_PORT}`, `--user-data-dir=${profile}`,
    '--no-first-run', '--no-default-browser-check', '--window-size=1100,800', 'about:blank',
  ], { stdio: 'ignore' });
  const cleanup = () => {
    try { chrome.kill(); } catch (e) { /* gone */ }
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch (e) { /* busy */ }
  };
  process.on('exit', cleanup);

  let pages = null;
  for (let i = 0; i < 50 && !pages; i++) {
    await wait(200);
    pages = await getJson(`http://127.0.0.1:${DEBUG_PORT}/json`).catch(() => null);
  }
  const page = pages && pages.find((p) => p.type === 'page');
  if (!page) {
    console.log('FAIL  could not start Chrome');
    process.exit(1);
  }
  const cdp = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => cdp.on('open', r));
  let nextId = 1;
  const pending = new Map();
  const errors = [];
  cdp.on('message', (data) => {
    const m = JSON.parse(data.toString());
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m);
      pending.delete(m.id);
    } else if (m.method === 'Runtime.exceptionThrown') {
      errors.push(m.params.exceptionDetails.text + ' ' + ((m.params.exceptionDetails.exception || {}).description || ''));
    }
  });
  const call = (method, params) => new Promise((resolve) => {
    const id = nextId++;
    pending.set(id, resolve);
    cdp.send(JSON.stringify({ id, method, params: params || {} }));
  });
  const evaluate = async (expr) => {
    const r = await call('Runtime.evaluate', { expression: expr, returnByValue: true });
    return r.result && r.result.result ? r.result.result.value : undefined;
  };
  const until = async (expr, ms = 15000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await evaluate(expr)) return true;
      await wait(150);
    }
    return false;
  };
  const key = async (k, code) => {
    await call('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, windowsVirtualKeyCode: k === 'Tab' ? 9 : 27 });
    await call('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: k === 'Tab' ? 9 : 27 });
    await wait(150);
  };
  const screenshot = async (name) => {
    const r = await call('Page.captureScreenshot', { format: 'png' });
    if (r.result && r.result.data) fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from(r.result.data, 'base64'));
  };
  const mapShown = () => evaluate(`!document.getElementById('map').hidden`);

  await call('Page.enable');
  await call('Runtime.enable');
  await call('Page.addScriptToEvaluateOnNewDocument', { source: TAP });
  await call('Page.navigate', { url: `http://${target}/` });
  await until(`document.querySelectorAll('#games button').length > 0`);
  await evaluate(`document.querySelector('#games button').click()`);
  await until(`document.querySelectorAll('#kids button:not(:disabled)').length > 0`);
  await evaluate(`document.querySelector('#kids button:not(:disabled)').click()`);
  report('joining a game', await until(`!document.getElementById('game').hidden`));

  report('the page is told where its kid is', await until(`window.__maps.some((m) => m.kids.some((k) => k.you && k.room > 0))`));
  const first = await evaluate(`window.__maps[window.__maps.length - 1]`);
  console.log('      ' + JSON.stringify(first));
  report('the room it is in counts as visited', first.kids.every((k) => first.visited.includes(k.room)));

  report('the map is hidden at first', !(await mapShown()));
  await key('Tab', 'Tab');
  report('Tab shows it', await mapShown());
  report('it shows the room the kid is in, and only that',
    await evaluate(`document.querySelectorAll('#map .room').length === ${first.visited.length}`));
  report('your kid is marked', await evaluate(`document.querySelectorAll('#map .kid.you').length === 1`));
  report('the list says where you are', await evaluate(`document.querySelector('#map-who li.you') !== null`));
  report('the picture of the room arrives and is drawn', await until(`document.querySelectorAll('#map image').length === 1`));
  await screenshot('map_1_start');
  await key('Tab', 'Tab');
  report('Tab hides it again', !(await mapShown()));
  await evaluate(`document.getElementById('map-btn').click()`);
  report('the Map button shows it', await mapShown());
  await key('Escape', 'Escape');
  report('Escape hides it', !(await mapShown()));

  // A world where everything has been found, with players all over it.
  const kids = [
    { name: 'Dave', kid: 3, room: 10, you: true }, { name: 'Bernard', kid: 5, room: 10, you: false },
    { name: 'Syd', kid: 1, room: 20, you: false }, { name: 'Wendy', kid: 2, room: 4, you: false },
    { name: 'Razor', kid: 4, room: 45, you: false },
  ];
  for (let i = 2; i <= 9; i++) kids.push({ name: 'Bernard ' + i, kid: 5, room: 9, you: false });
  await evaluate(`window.__ws.dispatchEvent(new MessageEvent('message', { data: ${JSON.stringify(JSON.stringify({ type: 'map', visited: ALL_ROOMS.concat([45]), kids }))} }))`);
  await evaluate(`document.getElementById('map-btn').click()`);
  report('every room on the map can be shown', await evaluate(`document.querySelectorAll('#map .room').length === ${ALL_ROOMS.length - 1}`));
  const doors = await evaluate(`document.querySelectorAll('#map .door').length`);
  report('every door between two rooms is drawn', doors === DOORS, `${doors} of ${DOORS}`);
  // Rooms sit where their doors lead: walking left out of the street takes
  // you to the front of the house, so it is drawn to the left.
  const at = await evaluate(`(() => {
    const out = {};
    for (const t of document.querySelectorAll('#map text.name')) out[t.textContent] = [t.getBBox().x, t.getBBox().y];
    return out;
  })()`);
  const left = (a, b) => at[a][0] < at[b][0];
  const above = (a, b) => at[a][1] < at[b][1];
  report('the street is to the right of the front of the house', left('Front of the house', 'Street'));
  report('the living room is to the right of the front hall, the library beyond it',
    left('Front hall', 'Living room') && left('Living room', 'Library'));
  report('the kitchen leads right to the dining room and the pantry', left('Kitchen', 'Dining room') && left('Dining room', 'Pantry'));
  // Walking up the screen through a door in the back wall goes up the map.
  report('the front door leads up from the front of the house to the hall', above('Front hall', 'Front of the house'));
  report('the kitchen is up from the hall', above('Kitchen', 'Front hall'));
  report('the back yard is up from the pantry, the garage up from the back yard',
    above('Back yard', 'Pantry') && above('Garage', 'Back yard'));
  report('the swimming pool is down from the back yard', above('Back yard', 'Swimming pool'));
  report('the statue hall is up from the upstairs hall, its rooms up from it',
    above('Statue hall', 'Upstairs hall') && above('Medical room', 'Statue hall') && above('Arcade', 'Statue hall'));
  report("the bedrooms are up from the top floor hall, the ladders lead further up",
    ["Edna's room", "Ed's room", "Ted's room", 'Radio room'].every((r) => above(r, 'Top floor hall')) &&
    above('Safe room', "Edna's room") && above('Green Tentacle', 'Radio room'));
  report('the observatory is up from the study', above('Observatory', 'Study'));
  report('the periscope room is up from the dungeon', above('Periscope room', 'Dungeon'));
  report('floors go up the map: top floor, first floor, ground floor, basement',
    above('Top floor hall', 'Upstairs hall') && above('Upstairs hall', 'Front hall') && above('Front hall', 'Basement'));
  const overlap = await evaluate(`(() => {
    const r = [...document.querySelectorAll('#map .room')].map((e) => e.getBBox());
    for (let i = 0; i < r.length; i++) for (let j = i + 1; j < r.length; j++) {
      const a = r[i], b = r[j];
      if (a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height) return true;
    }
    return false;
  })()`);
  report('no two rooms overlap', !overlap);
  const spill = await evaluate(`(() => {
    const rooms = [...document.querySelectorAll('#map .room')].map((e) => e.getBBox());
    return [...document.querySelectorAll('#map text.name')].filter((t) => {
      const b = t.getBBox();
      return !rooms.some((r) => b.x >= r.x && b.x + b.width <= r.x + r.width + 0.5 && b.y >= r.y - 0.5 && b.y + b.height <= r.y + r.height);
    }).map((t) => t.textContent);
  })()`);
  report('every room name fits in its box', spill.length === 0, spill.join(', '));
  const clash = await evaluate(`(() => {
    const names = [...document.querySelectorAll('#map text.name')].map((e) => e.getBBox());
    const dots = [...document.querySelectorAll('#map .kid circle')].map((e) => e.getBBox());
    return names.some((a) => dots.some((b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height));
  })()`);
  report('no kid covers the name of a room', !clash);
  report('a crowded room counts the rest', await evaluate(`[...document.querySelectorAll('#map text.more')].some((t) => t.textContent.startsWith('+'))`));
  report('a kid in a room off the map is listed as somewhere else',
    await evaluate(`[...document.querySelectorAll('#map-who li')].some((li) => li.textContent === 'Somewhere else: Razor')`));
  await screenshot('map_2_everything');

  report('no errors in the page', errors.length === 0, errors.join('; '));
  console.log(failed ? 'FAILED' : 'all checks passed');
  cleanup();
  process.exit(failed ? 1 : 0);
})();
