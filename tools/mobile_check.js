'use strict';

// Plays on an emulated phone in a real (headless) Chrome, with touch: taps
// must land where the finger is on the picture, in portrait and landscape.
//
// Usage: node mobile_check.js [host:port] [screenshot-dir]

const { spawn } = require('child_process');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8093';
const shots = process.argv[3] || path.join(__dirname, '..', 'probe');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const DEBUG_PORT = 9334;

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

// Runs before the page: remembers the pointer messages the page sends.
const TAP = `(() => {
  window.__sent = [];
  const realSend = WebSocket.prototype.send;
  WebSocket.prototype.send = function (data) {
    if (data instanceof Uint8Array && data[0] === 1) {
      window.__sent.push({ x: data[1] | (data[2] << 8), y: data[3] | (data[4] << 8), b: data[5] });
    }
    return realSend.call(this, data);
  };
})();`;

const PHONES = [
  { name: 'portrait', width: 390, height: 844 },
  { name: 'landscape', width: 844, height: 390 },
];

(async () => {
  fs.mkdirSync(shots, { recursive: true });
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'mansion-chrome-'));
  const chrome = spawn(CHROME, [
    '--headless=new', `--remote-debugging-port=${DEBUG_PORT}`, `--user-data-dir=${profile}`,
    '--no-first-run', '--no-default-browser-check', 'about:blank',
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
  const phone = async (p) => {
    await call('Emulation.setDeviceMetricsOverride', {
      width: p.width, height: p.height, deviceScaleFactor: 3, mobile: true,
      screenOrientation: p.width > p.height ? { type: 'landscapePrimary', angle: 90 } : { type: 'portraitPrimary', angle: 0 },
    });
    await wait(300);
  };
  // A finger on the glass: press and lift.
  const tap = async (x, y) => {
    await call('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await wait(40);
    await call('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await wait(60);
  };
  const tapElement = async (selectorExpr) => {
    const r = await evaluate(`(() => { const el = ${selectorExpr}; if (!el) return null; const b = el.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; })()`);
    if (!r) return false;
    await tap(r[0], r[1]);
    return true;
  };
  // Where a canvas is on the page, and whether its picture fills it
  // undistorted (4:3, the way the game was shown).
  const box = (id) => evaluate(`(() => {
    const c = document.getElementById('${id}');
    const b = c.getBoundingClientRect();
    return { left: b.left, top: b.top, width: b.width, height: b.height, fit: getComputedStyle(c).objectFit,
             view: [innerWidth, innerHeight], scrollH: document.documentElement.scrollHeight };
  })()`);
  const fourThree = (b) => b.fit === 'fill' && Math.abs(b.width / b.height - 4 / 3) < 0.02;
  const screenshot = async (name) => {
    const r = await call('Page.captureScreenshot', { format: 'png' });
    if (r.result && r.result.data) fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from(r.result.data, 'base64'));
  };

  await call('Page.enable');
  await call('Runtime.enable');
  await call('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  await call('Emulation.setEmitTouchEventsForMouse', { enabled: true, configuration: 'mobile' });
  await phone(PHONES[0]);
  await call('Page.addScriptToEvaluateOnNewDocument', { source: TAP });
  await call('Page.navigate', { url: `http://${target}/` });

  report('the page loads and lists a game', await until(`document.querySelectorAll('#games button').length > 0`));
  await screenshot('mobile_1_games');
  await tapElement(`document.querySelector('#games button')`);
  report('tapping a game shows the kids', await until(`!document.getElementById('lobby').hidden && document.querySelectorAll('#kids button:not(:disabled)').length > 0`));
  await screenshot('mobile_2_lobby');
  const kids = await box('pick');
  report('the kid selection screen is 4:3', fourThree(kids), `${kids.width.toFixed(0)}x${kids.height.toFixed(0)} ${kids.fit}`);
  report('text fields are big enough that the phone does not zoom in',
    await evaluate(`parseFloat(getComputedStyle(document.getElementById('say-text')).fontSize) >= 16`));
  await tapElement(`document.querySelector('#kids button:not(:disabled)')`);
  report('tapping a kid starts the game', await until(`!document.getElementById('game').hidden`));
  await wait(2500);

  for (const p of PHONES) {
    await phone(p);
    await wait(500);
    const pic = await box('screen');
    console.log(`      ${p.name}: picture at ${pic.left.toFixed(0)},${pic.top.toFixed(0)} ${pic.width.toFixed(0)}x${pic.height.toFixed(0)}, object-fit ${pic.fit}`);
    report(`${p.name}: the picture is 4:3 and fills its element`, fourThree(pic));
    report(`${p.name}: there is a button to skip dialogue`,
      await evaluate(`getComputedStyle(document.getElementById('skip')).display !== 'none'`));
    report(`${p.name}: the page fits the screen without scrolling`, pic.scrollH <= pic.view[1] + 1, `${pic.scrollH} > ${pic.view[1]}`);
    report(`${p.name}: the picture fills most of the width or the height`,
      pic.width >= 0.9 * pic.view[0] || pic.height >= 0.6 * pic.view[1], `${pic.width.toFixed(0)}x${pic.height.toFixed(0)} on ${pic.view.join('x')}`);

    // Tap at known points of the picture and see what the page sends.
    let worst = 0;
    for (const [gx, gy] of [[10, 10], [160, 100], [310, 190], [40, 160], [280, 60]]) {
      await evaluate('window.__sent.length = 0');
      const x = pic.left + ((gx + 0.5) / 320) * pic.width;
      const y = pic.top + ((gy + 0.5) / 200) * pic.height;
      await tap(x, y);
      await wait(120);
      const sent = await evaluate('window.__sent.slice()');
      const click = sent.find((m) => m.b & 1);
      const off = click ? Math.max(Math.abs(click.x - gx), Math.abs(click.y - gy)) : 999;
      worst = Math.max(worst, off);
      if (off > 1) console.log(`      tap at ${gx},${gy} clicked ${click ? click.x + ',' + click.y : 'nothing'}`);
    }
    report(`${p.name}: a tap clicks where the finger is`, worst <= 1, `off by ${worst}`);
    await screenshot(`mobile_3_${p.name}`);
  }

  // The list of games on a phone on its side: it may not fit, but its top
  // must be reachable.
  await tapElement(`document.getElementById('leave')`);
  await tapElement(`document.getElementById('to-games')`);
  await until(`!document.getElementById('hub').hidden`);
  await evaluate('scrollTo(0, 0)');
  const h1 = await evaluate(`document.querySelector('#hub h1').getBoundingClientRect().top`);
  report('landscape: the top of the list of games can be seen', h1 >= 0, `heading at ${h1}`);
  await screenshot('mobile_4_games_landscape');

  report('no errors in the page', errors.length === 0, errors.join('; '));
  console.log(failed ? 'FAILED' : 'all checks passed');
  cleanup();
  process.exit(failed ? 1 : 0);
})();
