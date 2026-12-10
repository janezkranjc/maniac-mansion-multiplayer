'use strict';

// Plays the game in a real (headless) Chrome and checks what the page does:
// the list of games, picking a kid, the picture, and above all the sound —
// measured at the output of the page's own audio graph.
//
// Usage: node browser_check.js [host:port] [screenshot-dir]

const { spawn } = require('child_process');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const target = process.argv[2] || '127.0.0.1:8093';
const shots = process.argv[3] || path.join(__dirname, '..', 'probe');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const DEBUG_PORT = 9333;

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

// Runs in the page before its own script: taps whatever the page sends to
// the speakers, and counts the pieces of sound it schedules.
const TAP = `(() => {
  const RealAC = window.AudioContext || window.webkitAudioContext;
  if (!RealAC) return;
  window.__audio = { contexts: 0, starts: 0, seconds: 0 };
  const realConnect = AudioNode.prototype.connect;
  AudioNode.prototype.connect = function (dest, ...rest) {
    const out = realConnect.call(this, dest, ...rest);
    if (dest === this.context.destination && !this.context.__tap) {
      const an = this.context.createAnalyser();
      an.fftSize = 2048;
      realConnect.call(this, an);
      this.context.__tap = an;
      window.__audio.ctx = this.context;
      window.__audio.analyser = an;
      window.__audio.contexts++;
    }
    return out;
  };
  const realStart = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...args) {
    window.__audio.starts++;
    window.__audio.seconds += this.buffer ? this.buffer.duration : 0;
    return realStart.apply(this, args);
  };
  // Loudness and pitch of what is going out right now.
  window.__audioSample = () => {
    const a = window.__audio;
    if (!a.analyser) return { state: a.ctx ? a.ctx.state : 'none', rms: 0, hz: 0, starts: a.starts, seconds: a.seconds };
    const buf = new Float32Array(a.analyser.fftSize);
    a.analyser.getFloatTimeDomainData(buf);
    let sum = 0, mean = 0, crossings = 0;
    for (const v of buf) mean += v;
    mean /= buf.length;
    for (let i = 0; i < buf.length; i++) {
      const v = buf[i] - mean;
      sum += v * v;
      if (i && (buf[i - 1] - mean) * v < 0) crossings++;
    }
    return {
      state: a.ctx.state,
      rms: Math.sqrt(sum / buf.length),
      hz: Math.round((crossings / 2) * a.ctx.sampleRate / buf.length),
      starts: a.starts,
      seconds: a.seconds,
    };
  };
})();`;

(async () => {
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
  const consoleErrors = [];
  cdp.on('message', (data) => {
    const m = JSON.parse(data.toString());
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m);
      pending.delete(m.id);
    } else if (m.method === 'Runtime.exceptionThrown') {
      consoleErrors.push(m.params.exceptionDetails.text + ' ' + ((m.params.exceptionDetails.exception || {}).description || ''));
    } else if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') {
      consoleErrors.push(m.params.entry.text);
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
  // Real mouse input, as a person would give it.
  const clickAt = async (x, y) => {
    await call('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await call('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await call('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  };
  const clickElement = async (selectorExpr) => {
    const r = await evaluate(`(() => { const el = ${selectorExpr}; if (!el) return null; const b = el.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; })()`);
    if (!r) return false;
    await clickAt(r[0], r[1]);
    return true;
  };
  // A click at a position on the game's 320x200 screen.
  const clickGame = async (gx, gy) => {
    const r = await evaluate(`(() => { const b = document.getElementById('screen').getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; })()`);
    await clickAt(r[0] + ((gx + 0.5) / 320) * r[2], r[1] + ((gy + 0.5) / 200) * r[3]);
  };
  const screenshot = async (name) => {
    const r = await call('Page.captureScreenshot', { format: 'png' });
    if (r.result && r.result.data) fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from(r.result.data, 'base64'));
  };
  // Listen to the page's output for a while.
  const listen = async (ms) => {
    const samples = [];
    const end = Date.now() + ms;
    while (Date.now() < end) {
      samples.push(await evaluate('window.__audioSample()'));
      await wait(60);
    }
    const loud = samples.filter((s) => s && s.rms > 0.005);
    const hz = loud.map((s) => s.hz).sort((a, b) => a - b);
    return {
      samples: samples.length,
      loud: loud.length,
      peak: Math.max(0, ...samples.map((s) => (s ? s.rms : 0))),
      medianHz: hz.length ? hz[hz.length >> 1] : 0,
      last: samples[samples.length - 1],
    };
  };

  await call('Page.enable');
  await call('Runtime.enable');
  await call('Log.enable');
  await call('Page.addScriptToEvaluateOnNewDocument', { source: TAP });
  await call('Page.navigate', { url: `http://${target}/` });

  // --- The list of games
  report('the page loads and lists a game', await until(`document.querySelectorAll('#games button').length > 0`));
  await screenshot('browser_1_games');
  report('the kid selection screen is hidden until a game is picked',
    await evaluate(`document.getElementById('lobby').hidden && !document.getElementById('hub').hidden`));

  await clickElement(`document.querySelector('#games button')`);
  report('clicking a game shows its kid selection screen',
    await until(`!document.getElementById('lobby').hidden && document.querySelectorAll('#kids button').length === 7`));
  await until(`[...document.querySelectorAll('#kids button')].some((b) => !b.disabled)`);
  await wait(500);
  const lobbyPixels = await evaluate(`(() => { const c = document.getElementById('pick'); const d = c.getContext('2d').getImageData(0, 0, 320, 200).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] | d[i + 1] | d[i + 2]) n++; return n; })()`);
  report('the selection screen is drawn', lobbyPixels > 5000, `${lobbyPixels} lit pixels`);
  await screenshot('browser_2_kids');

  // --- Joining
  await clickElement(`[...document.querySelectorAll('#kids button')].find((b) => b.textContent.startsWith('Dave'))`);
  report('picking Dave starts the game', await until(`!document.getElementById('game').hidden`));
  await wait(1500);
  const gamePixels = await evaluate(`(() => { const c = document.getElementById('screen'); const d = c.getContext('2d').getImageData(0, 0, 320, 200).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] | d[i + 1] | d[i + 2]) n++; return n; })()`);
  report('the game picture is drawn', gamePixels > 5000, `${gamePixels} lit pixels`);
  const first = await evaluate('window.__audioSample()');
  report('the page has a running sound output after the join click', first && first.state === 'running', first && first.state);
  await screenshot('browser_3_outside');

  // --- Walk to the front door (about a minute of game time)
  await clickGame(2, 125);
  await wait(18000);
  for (let i = 0; i < 3; i++) {
    await clickGame(5, 130);
    await wait(15500);
  }
  await screenshot('browser_4_door');

  const ring = async () => {
    await clickGame(20, 156);   // Push
    await wait(700);
    await clickGame(196, 43);   // doorbell
    await wait(700);
    await clickGame(196, 43);   // again: do it
  };

  // --- Ring the doorbell and listen. The bell lasts about three seconds
  // and cannot be rung again straight away, so the Sound button is tried
  // while it is still ringing.
  const quiet = await listen(1500);
  report('it is quiet before the bell', quiet.loud === 0, `peak ${quiet.peak.toFixed(4)}`);
  const before = await evaluate('window.__audioSample()');
  await ring();
  let started = false;
  for (let i = 0; i < 80 && !started; i++) {
    const s = await evaluate('window.__audioSample()');
    started = s.rms > 0.005;
    if (!started) await wait(50);
  }
  const heard = await listen(900);
  report('ringing the doorbell makes the page play sound', started && heard.loud >= 5,
    `${heard.loud} of ${heard.samples} samples loud, peak ${heard.peak.toFixed(3)}`);
  report('it is a bell-like tone, not noise', heard.medianHz >= 150 && heard.medianHz <= 700, `about ${heard.medianHz} Hz`);

  await clickElement(`document.getElementById('sound')`);
  report('the Sound button switches to off', (await evaluate(`document.getElementById('sound').textContent`)) === 'Sound: off');
  await wait(120);
  const b2 = await evaluate('window.__audioSample()');
  const muted = await listen(700);
  const a2 = await evaluate('window.__audioSample()');
  report('with sound off the bell keeps arriving but nothing is heard', muted.loud === 0 && a2.starts > b2.starts,
    `${a2.starts - b2.starts} more pieces, peak ${muted.peak.toFixed(4)}`);

  await clickElement(`document.getElementById('sound')`);
  report('the Sound button switches back on', (await evaluate(`document.getElementById('sound').textContent`)) === 'Sound: on');
  const again = await listen(700);
  report('with sound back on the rest of the bell is heard', again.loud >= 3, `${again.loud} samples loud, peak ${again.peak.toFixed(3)}`);

  await wait(3000);
  const after = await evaluate('window.__audioSample()');
  report('the page scheduled the pieces of sound it was sent', after.starts - before.starts >= 20,
    `${after.starts - before.starts} pieces, ${(after.seconds - before.seconds).toFixed(1)} s`);
  await screenshot('browser_5_bell');

  report('the page reported no script errors', consoleErrors.length === 0, consoleErrors.slice(0, 3).join(' | '));

  cdp.close();
  cleanup();
  console.log(failed ? `${failed} check(s) failed` : 'all checks passed');
  process.exit(failed ? 1 : 0);
})();
