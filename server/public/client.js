'use strict';

(() => {
  const WIDTH = 320;
  const HEIGHT = 200;
  const MSG_FRAME = 1;
  const MSG_PALETTE = 2;
  const MSG_LOBBY = 3;
  const MSG_AUDIO = 4;

  const hubEl = document.getElementById('hub');
  const gamesEl = document.getElementById('games');
  const hubStatusEl = document.getElementById('hub-status');
  const createForm = document.getElementById('create');
  const createName = document.getElementById('create-name');
  const createDupes = document.getElementById('create-dupes');
  const createPassword = document.getElementById('create-password');
  const createGo = document.getElementById('create-go');
  const gameNameEl = document.getElementById('game-name');
  const gameModeEl = document.getElementById('game-mode');
  const lobbyEl = document.getElementById('lobby');
  const kidsEl = document.getElementById('kids');
  const statusEl = document.getElementById('status');
  const gameEl = document.getElementById('game');
  const whoEl = document.getElementById('who');
  const canvas = document.getElementById('screen');
  const ctx = canvas.getContext('2d');
  const pick = document.getElementById('pick');
  const pickCtx = pick.getContext('2d');
  const pickImage = pickCtx.createImageData(WIDTH, HEIGHT);
  const pickRgba = new Uint32Array(pickImage.data.buffer);
  const pickIndexed = new Uint8Array(WIDTH * HEIGHT);
  const sayForm = document.getElementById('say');
  const sayText = document.getElementById('say-text');
  let lobby = null;      // last lobby state from the server
  let hoverKid = 0;      // kid whose portrait the pointer is over

  // The game screen as palette indices, and the same thing as RGBA.
  const indexed = new Uint8Array(WIDTH * HEIGHT);
  const image = ctx.createImageData(WIDTH, HEIGHT);
  const rgba = new Uint32Array(image.data.buffer);
  const palette = new Uint32Array(256).fill(0xFF000000);

  let ws = null;
  let playing = false;
  let kidNames = {};
  let cursorVisible = true;
  let mouseX = WIDTH / 2;
  let mouseY = HEIGHT / 2;
  let mouseInside = false;
  let mouseDirty = false;
  let pendingButtons = 0;

  function setStatus(text, isError) {
    statusEl.textContent = text;
    statusEl.classList.toggle('error', !!isError);
  }

  let inGame = false;    // looking at one game (its kid selection screen, or playing)

  function setHubStatus(text, isError) {
    hubStatusEl.textContent = text;
    hubStatusEl.classList.toggle('error', !!isError);
  }

  function showHub() {
    noticesEl.replaceChildren();
    playing = false;
    inGame = false;
    lobby = null;
    sayForm.hidden = true;
    gameEl.hidden = true;
    lobbyEl.hidden = true;
    hubEl.hidden = false;
  }

  function showLobby() {
    playing = false;
    sayForm.hidden = true;
    gameEl.hidden = true;
    hubEl.hidden = true;
    lobbyEl.hidden = false;
  }

  // Somebody joined or left the game we are in.
  const noticesEl = document.getElementById('notices');
  const NOTICE_WORDS = { joined: ' joined', left: ' left', died: ' died' };

  function showNotice(msg) {
    const words = NOTICE_WORDS[msg.event];
    if (!words || !inGame) return;
    const line = document.createElement('div');
    line.textContent = (typeof msg.name === 'string' && msg.name ? msg.name : kidNames[msg.kid] || 'A player') + words;
    noticesEl.append(line);
    while (noticesEl.children.length > 4) noticesEl.firstChild.remove();
    setTimeout(() => line.classList.add('fading'), 4000);
    setTimeout(() => line.remove(), 4700);
  }

  function send(obj) {
    if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj));
  }

  // A locked game asks for its password under its entry in the list. The
  // list is redrawn whenever it changes, so what was typed is kept here.
  let unlocking = null; // { id, value, focused }

  function unlockForm(g) {
    const form = document.createElement('form');
    form.className = 'unlock';
    form.autocomplete = 'off';
    const input = document.createElement('input');
    input.type = 'text';
    input.maxLength = 32;
    input.placeholder = 'Password';
    input.setAttribute('aria-label', 'Password for ' + g.name);
    input.spellcheck = false;
    input.autocapitalize = 'off';
    input.value = unlocking.value;
    input.addEventListener('input', () => { unlocking.value = input.value; });
    input.addEventListener('focus', () => { unlocking.focused = true; });
    input.addEventListener('blur', () => { unlocking.focused = false; });
    const go = document.createElement('button');
    go.type = 'submit';
    go.textContent = 'Enter';
    form.append(input, go);
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      unlockAudio();
      send({ type: 'enter', game: g.id, password: input.value });
    });
    if (unlocking.focused) setTimeout(() => input.focus(), 0);
    return form;
  }

  function askPassword(id, reason) {
    if (!unlocking || unlocking.id !== id) unlocking = { id, value: '', focused: true };
    else unlocking.focused = true;
    if (lastGames) renderGames(lastGames);
    if (reason) setHubStatus(reason, true);
    else setHubStatus('That game has a password.');
  }

  let lastGames = null;

  // The list of games; names are other people's text, so only textContent.
  function renderGames(msg) {
    lastGames = msg;
    gamesEl.textContent = '';
    if (unlocking && !msg.games.some((g) => g.id === unlocking.id)) unlocking = null;
    for (const g of msg.games) {
      const li = document.createElement('li');
      const b = document.createElement('button');
      b.type = 'button';
      const name = document.createElement('span');
      name.textContent = g.name;
      const meta = document.createElement('span');
      meta.className = 'meta';
      meta.textContent = (g.locked ? '🔒 ' : '') + g.players + ' / ' + g.max + ' playing · ' + (g.dupes ? 'several per kid' : 'one per kid');
      b.append(name, meta);
      b.addEventListener('click', () => {
        unlockAudio();
        if (g.locked) askPassword(g.id);
        else send({ type: 'enter', game: g.id });
      });
      li.append(b);
      if (g.locked && unlocking && unlocking.id === g.id) li.append(unlockForm(g));
      gamesEl.append(li);
    }
    if (!msg.games.length) {
      const li = document.createElement('li');
      li.className = 'empty';
      li.textContent = 'No games yet. Start one below.';
      gamesEl.append(li);
    }
    createGo.disabled = !msg.canCreate;
    if (!hubStatusEl.classList.contains('error'))
      setHubStatus(msg.canCreate ? 'Pick a game to join, or start your own.' : 'Pick a game to join. (No room for more games right now.)');
  }

  createForm.addEventListener('submit', (e) => {
    e.preventDefault();
    unlockAudio();
    setHubStatus('Starting a new world…');
    send({ type: 'create', name: createName.value, dupes: createDupes.checked, password: createPassword.value });
  });
  document.getElementById('to-games').addEventListener('click', () => {
    send({ type: 'games' });
    showHub();
  });

  function showGame(kid, name) {
    playing = true;
    lobbyEl.hidden = true;
    gameEl.hidden = false;
    sayForm.hidden = false;
    sayText.value = '';
    whoEl.textContent = 'Playing as ' + (name || kidNames[kid] || 'kid ' + kid);
    indexed.fill(0);
    canvas.focus();
  }

  function join(kid) {
    if (!lobby || !lobby.ready || kid.taken) return;
    setStatus('Joining as ' + kid.name + '…');
    unlockAudio();
    ws.send(JSON.stringify({ type: 'join', kid: kid.id }));
  }

  function renderLobby(state) {
    lobby = state;
    kidsEl.textContent = '';
    for (const kid of state.kids) {
      kidNames[kid.id] = kid.name;
      const b = document.createElement('button');
      b.type = 'button';
      b.disabled = kid.taken || !state.ready;
      const several = state.game && state.game.dupes;
      b.textContent = several && kid.playing ? kid.name + ' ×' + kid.playing : kid.name;
      b.title = kid.taken ? (several ? 'This game is full' : kid.name + ' is being played') : 'Join as ' + kid.name;
      b.classList.toggle('hot', kid.id === hoverKid && !b.disabled);
      b.addEventListener('click', () => join(kid));
      kidsEl.append(b);
    }
    if (!state.ready) setStatus('The world is starting up…');
    else if (!statusEl.classList.contains('error') && !statusEl.textContent.startsWith('Joining'))
      setStatus(state.game && state.game.dupes
        ? 'Pick any kid. Framed kids are already in the mansion; you can still be one of them.'
        : 'Pick a kid nobody is playing. Framed kids are already in the mansion.');
    if (state.game) {
      gameNameEl.textContent = state.game.name;
      gameModeEl.textContent = '· ' + state.players + ' / ' + state.game.max + ' playing · ' + (state.game.dupes ? 'several per kid' : 'one per kid');
    }
    drawPick();
  }

  // The selection screen itself comes from the game; we only add a hover
  // outline around the portrait under the pointer.
  function drawPick() {
    for (let i = 0; i < pickIndexed.length; i++) pickRgba[i] = palette[pickIndexed[i]];
    const kid = lobby && lobby.kids.find((k) => k.id === hoverKid);
    if (kid && kid.rect && !kid.taken && lobby.ready) {
      const r = kid.rect;
      const color = 0xFF55FFFF; // yellow
      for (let x = r.x + 4; x < r.x + r.w - 4; x++) {
        pickRgba[(r.y + 6) * WIDTH + x] = color;
        pickRgba[(r.y + r.h - 7) * WIDTH + x] = color;
      }
      for (let y = r.y + 6; y < r.y + r.h - 6; y++) {
        pickRgba[y * WIDTH + r.x + 4] = color;
        pickRgba[y * WIDTH + r.x + r.w - 5] = color;
      }
    }
    pickCtx.putImageData(pickImage, 0, 0);
  }

  function kidAt(e) {
    if (!lobby) return null;
    const r = pick.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * WIDTH;
    const y = ((e.clientY - r.top) / r.height) * HEIGHT;
    return lobby.kids.find((k) => k.rect && x >= k.rect.x && x < k.rect.x + k.rect.w &&
      y >= k.rect.y && y < k.rect.y + k.rect.h) || null;
  }

  function setHover(kid) {
    const id = kid ? kid.id : 0;
    if (id === hoverKid) return;
    hoverKid = id;
    pick.classList.toggle('can-join', !!kid && !kid.taken && lobby.ready);
    if (lobby) renderLobby(lobby);
    if (kid && lobby.ready && !statusEl.textContent.startsWith('Joining')) {
      const full = lobby.game && lobby.game.dupes && kid.taken;
      setStatus(full ? 'This game is full.' : kid.taken ? kid.name + ' is already being played.' : 'Join as ' + kid.name);
    }
  }

  pick.addEventListener('pointermove', (e) => setHover(kidAt(e)));
  pick.addEventListener('pointerleave', () => setHover(null));
  pick.addEventListener('pointerdown', (e) => {
    const kid = kidAt(e);
    if (kid) join(kid);
  });

  // --- Drawing ---------------------------------------------------------

  function blit() {
    for (let i = 0; i < indexed.length; i++) rgba[i] = palette[indexed[i]];
    drawCursor();
    shownCursorColor = cursorColor();
    ctx.putImageData(image, 0, 0);
  }

  // The DOS game's own cursor (ScummVM's ScummEngine_v2::setBuiltinCursor):
  // a cross-hair with arrow heads pointing at the middle, 23x21 with the
  // hot spot in the centre, flashing white, white, light grey, dark grey,
  // two game frames each.
  const CURSOR = (() => {
    const at = [];
    for (let i = 0; i < 7; i++) at.push([-5 - i, 0], [5 + i, 0]);
    for (let i = 0; i < 8; i++) at.push([0, -3 - i], [0, 3 + i]);
    for (let i = 1; i <= 3; i++) {
      at.push([-5 - i, -i], [-5 - i, i], [5 + i, -i], [5 + i, i]);
      at.push([-i, -3 - i], [i, -3 - i], [-i, 3 + i], [i, 3 + i]);
    }
    at.push([-7, -1], [7, -1], [-7, 1], [7, 1], [-1, -5], [1, -5], [-1, 5], [1, 5]);
    return at;
  })();
  const CURSOR_COLORS = [15, 15, 7, 8];
  const GAME_FRAME_MS = 4 * 4 * 1000 * 5041 / 1193182;   // 4 jiffies

  function cursorColor() {
    const frame = Math.floor(performance.now() / GAME_FRAME_MS);
    return palette[CURSOR_COLORS[(frame >> 1) & 3]];
  }

  function drawCursor() {
    if (!cursorVisible || !mouseInside) return;
    const color = cursorColor();
    for (const [dx, dy] of CURSOR) {
      const x = mouseX + dx;
      const y = mouseY + dy;
      if (x >= 0 && x < WIDTH && y >= 0 && y < HEIGHT) rgba[y * WIDTH + x] = color;
    }
  }

  // Keep it flashing while the picture itself stands still.
  let shownCursorColor = 0;
  setInterval(() => {
    if (!playing || !cursorVisible || !mouseInside) return;
    if (cursorColor() !== shownCursorColor) blit();
  }, GAME_FRAME_MS);

  function onPalette(bytes) {
    for (let i = 0; i < 256; i++) {
      const r = bytes[1 + i * 3];
      const g = bytes[2 + i * 3];
      const b = bytes[3 + i * 3];
      palette[i] = 0xFF000000 | (b << 16) | (g << 8) | r;
    }
    blit();
    drawPick();
  }

  // Frame body, after undoing the run-length coding:
  // [skip u16][count u16][count bytes] ... relative to our copy.
  const unpacked = new Uint8Array(WIDTH * HEIGHT * 2);

  // PackBits: control byte n < 128 copies n+1 bytes, n > 128 repeats the
  // next byte 257-n times.
  function unpack(bytes, from) {
    let i = from;
    let o = 0;
    while (i < bytes.length) {
      const c = bytes[i++];
      if (c < 128) {
        const n = c + 1;
        if (i + n > bytes.length || o + n > unpacked.length) return -1;
        unpacked.set(bytes.subarray(i, i + n), o);
        i += n;
        o += n;
      } else if (c > 128) {
        const n = 257 - c;
        if (i >= bytes.length || o + n > unpacked.length) return -1;
        unpacked.fill(bytes[i++], o, o + n);
        o += n;
      }
    }
    return o;
  }

  function onFrame(bytes) {
    cursorVisible = bytes[1] !== 0;
    const len = unpack(bytes, 4);
    let pos = 0;
    let i = 0;
    while (i + 4 <= len) {
      pos += unpacked[i] | (unpacked[i + 1] << 8);
      const n = unpacked[i + 2] | (unpacked[i + 3] << 8);
      i += 4;
      if (pos + n > indexed.length || i + n > len) break;
      indexed.set(unpacked.subarray(i, i + n), pos);
      pos += n;
      i += n;
    }
    blit();
  }

  // --- Sound -----------------------------------------------------------

  // The server sends the game's sound as short pieces of 16 bit mono; they
  // are queued one after the other, a little behind real time.
  const AUDIO_LEAD = 0.12;   // seconds of safety when starting a run
  const AUDIO_MAX_AHEAD = 0.6;
  const AUDIO_GAIN = 3;
  const soundBtn = document.getElementById('sound');
  let audio = null;
  let audioGain = null;
  let audioNext = 0;
  let muted = localStorage.getItem('mansion-muted') === '1';

  function showSoundState() {
    soundBtn.textContent = muted ? 'Sound: off' : 'Sound: on';
    soundBtn.setAttribute('aria-pressed', String(!muted));
  }

  // Browsers only let sound start from a click, so this runs when joining.
  function unlockAudio() {
    if (!audio) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      audio = new AC();
      audioGain = audio.createGain();
      audioGain.connect(audio.destination);
    }
    audioGain.gain.value = muted ? 0 : AUDIO_GAIN;
    if (audio.state === 'suspended') audio.resume();
  }

  function onAudio(buffer) {
    if (!audio || audio.state !== 'running' || !playing) return;
    const head = new Uint8Array(buffer, 0, 4);
    const rate = head[1] | (head[2] << 8);
    const pcm = new Int16Array(buffer, 4, (buffer.byteLength - 4) >> 1);
    if (!pcm.length || !rate) return;

    const buf = audio.createBuffer(1, pcm.length, rate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < pcm.length; i++) data[i] = pcm[i] / 32768;

    const now = audio.currentTime;
    if (audioNext < now + 0.01) audioNext = now + AUDIO_LEAD;   // fell behind, or first piece
    if (audioNext > now + AUDIO_MAX_AHEAD) return;                // too far ahead: drop
    const src = audio.createBufferSource();
    src.buffer = buf;
    src.connect(audioGain);
    src.start(audioNext);
    audioNext += buf.duration;
  }

  soundBtn.addEventListener('click', () => {
    muted = !muted;
    localStorage.setItem('mansion-muted', muted ? '1' : '0');
    unlockAudio();
    showSoundState();
  });
  showSoundState();

  // --- Input -----------------------------------------------------------

  function updateMouse(e) {
    const r = canvas.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * WIDTH);
    const y = Math.floor(((e.clientY - r.top) / r.height) * HEIGHT);
    mouseX = Math.max(0, Math.min(WIDTH - 1, x));
    mouseY = Math.max(0, Math.min(HEIGHT - 1, y));
    mouseInside = true;
    mouseDirty = true;
  }

  function sendMouse() {
    if (!playing || !ws || ws.readyState !== 1) return;
    if (!mouseDirty && !pendingButtons) return;
    const buf = new Uint8Array(6);
    buf[0] = 1;
    buf[1] = mouseX & 0xFF;
    buf[2] = mouseX >> 8;
    buf[3] = mouseY & 0xFF;
    buf[4] = mouseY >> 8;
    buf[5] = pendingButtons;
    ws.send(buf);
    mouseDirty = false;
    pendingButtons = 0;
  }

  canvas.addEventListener('pointermove', (e) => {
    updateMouse(e);
    blit();
  });
  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    updateMouse(e);
    if (e.button !== 0) return;
    pendingButtons |= 1;
    sendMouse();
    blit();
  });
  canvas.addEventListener('pointerleave', () => {
    mouseInside = false;
    blit();
  });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  setInterval(sendMouse, 50);

  // --- Talking -----------------------------------------------------------

  // The line to say is always there while playing; the Talk verb (or a
  // click) puts the cursor in it.
  function openSay() {
    sayForm.hidden = false;
    sayText.focus();
  }

  function closeSay() {
    sayText.blur();
    canvas.focus();
  }

  sayForm.addEventListener('submit', (e) => {
    e.preventDefault();
    const text = sayText.value.trim();
    if (text && ws && ws.readyState === 1) ws.send(JSON.stringify({ type: 'say', text }));
    sayText.value = '';
    closeSay();
  });
  sayText.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      closeSay();
    }
  });

  window.addEventListener('keydown', (e) => {
    if (!playing || e.ctrlKey || e.metaKey || e.altKey) return;
    // Typing a line to say is not game input.
    if (document.activeElement === sayText) return;
    let code = 0;
    if (e.key === '.') code = 46;
    else if (e.key.length === 1 && /[a-z]/i.test(e.key)) code = e.key.toLowerCase().charCodeAt(0);
    if (!code) return;
    e.preventDefault();
    ws.send(new Uint8Array([2, code]));
  });

  // On a phone there is no '.' key to skip a line of dialogue.
  document.getElementById('skip').addEventListener('click', () => {
    if (playing && ws && ws.readyState === 1) ws.send(new Uint8Array([2, 46]));
  });

  document.getElementById('leave').addEventListener('click', () => {
    if (ws && ws.readyState === 1) ws.send(JSON.stringify({ type: 'leave' }));
    setStatus('');
    showLobby();
  });

  // --- Connection ------------------------------------------------------

  function connect() {
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    ws = new WebSocket(proto + '//' + location.host + '/ws?hub=1');
    ws.binaryType = 'arraybuffer';

    ws.addEventListener('open', () => {
      hubStatusEl.classList.remove('error');
      setHubStatus('');
    });

    ws.addEventListener('message', (e) => {
      if (typeof e.data === 'string') {
        const msg = JSON.parse(e.data);
        if (msg.type === 'games') {
          if (!inGame) {
            showHub();
            renderGames(msg);
          }
        } else if (msg.type === 'locked') {
          askPassword(msg.game, msg.reason);
        } else if (msg.type === 'entered') {
          inGame = true;
          unlocking = null;
          createPassword.value = '';
          hubStatusEl.classList.remove('error');
          setStatus('');
          showLobby();
        } else if (msg.type === 'closed') {
          // The game we were in is gone.
          showHub();
          setHubStatus('That game was closed.', true);
          send({ type: 'games' });
        } else if (msg.type === 'error') {
          setHubStatus(msg.reason || 'That did not work.', true);
        } else if (msg.type === 'lobby') {
          if (!playing && inGame) renderLobby(msg);
        } else if (msg.type === 'notice') {
          showNotice(msg);
        } else if (msg.type === 'talk') {
          if (playing) openSay();
        } else if (msg.type === 'joined') {
          showGame(msg.kid, msg.name);
        } else if (msg.type === 'rejected') {
          setStatus('Somebody else just took that kid. Pick another.', true);
          showLobby();
        } else if (msg.type === 'kicked') {
          setStatus(msg.reason || 'Disconnected from the world.', true);
          showLobby();
        }
        return;
      }
      const bytes = new Uint8Array(e.data);
      if (bytes[0] === MSG_AUDIO) {
        onAudio(e.data);
        return;
      }
      if (bytes[0] === MSG_FRAME) onFrame(bytes);
      else if (bytes[0] === MSG_PALETTE) onPalette(bytes);
      else if (bytes[0] === MSG_LOBBY) {
        pickIndexed.set(bytes.subarray(1, 1 + pickIndexed.length));
        drawPick();
      }
    });

    ws.addEventListener('close', () => {
      showHub();
      setHubStatus('Connection lost. Reconnecting…', true);
      gamesEl.textContent = '';
      kidsEl.textContent = '';
      setTimeout(connect, 1500);
    });
  }

  connect();
})();
