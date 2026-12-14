'use strict';

(() => {
  const WIDTH = 320;
  const HEIGHT = 200;
  const MSG_FRAME = 1;
  const MSG_PALETTE = 2;
  const MSG_LOBBY = 3;
  const MSG_AUDIO = 4;
  const MSG_ROOMS = 5;

  const hubEl = document.getElementById('hub');
  const gamesEl = document.getElementById('games');
  const hubStatusEl = document.getElementById('hub-status');
  const createForm = document.getElementById('create');
  const createName = document.getElementById('create-name');
  const createDupes = document.getElementById('create-dupes');
  const createEdna = document.getElementById('create-edna');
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
    toggleMap(false);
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
      meta.textContent = (g.locked ? '🔒 ' : '') + g.players + ' / ' + g.max + ' playing · ' + (g.dupes ? 'several per kid' : 'one per kid') + (g.edna ? ' · Edna mode' : '');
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
    send({ type: 'create', name: createName.value, dupes: createDupes.checked, edna: createEdna.checked, password: createPassword.value });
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
      // Nurse Edna is only ever one player.
      const several = state.game && state.game.dupes && kid.id !== 10;
      b.textContent = several && kid.playing ? kid.name + ' ×' + kid.playing : kid.name;
      b.title = kid.taken ? (several ? 'This game is full' : kid.name + ' is being played') : 'Join as ' + kid.name;
      if (kid.id === 10) b.classList.add('edna');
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
      gameModeEl.textContent = '· ' + state.players + ' / ' + state.game.max + ' playing · ' + (state.game.dupes ? 'several per kid' : 'one per kid') + (state.game.edna ? ' · Edna mode' : '');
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

  // --- Map ---------------------------------------------------------------

  // The mansion floor by floor, each room drawn from the game's own picture
  // of it, as wide as the room really is. Units are the game's 8 pixel
  // columns; a room is 16 of them high, drawn 1.2 times as tall since the
  // game's pixels were taller than wide on a 4:3 screen.
  //
  // Rooms are placed the way you walk: a door at the left edge of a room
  // leads to the room drawn on its left, a door in the back wall (walking
  // up the screen) to the room drawn above, and the way back out (walking
  // down) to the room below. Ladders and hatches up lead above too.
  //   id: [name, x, row, width]
  const ROOMS = {
    // Top floor
    20: ['Green Tentacle', -30, 0, 80], 9: ['Safe room', 53, 0, 40],
    21: ['Radio room', -11, 1, 46], 19: ["Edna's room", 38, 1, 44], 26: ["Ed's room", 85, 1, 44],
    25: ["Ted's room", 132, 1, 60], 24: ['Bathroom', 195, 1, 40], 28: ['Observatory', 238, 1, 40],
    23: ['Darkroom', -76, 2, 40], 12: ['Staircase', -33, 2, 80], 38: ['Top floor hall', 50, 2, 80],
    27: ['Study', 133, 2, 48], 15: ['Attic', 184, 2, 40],
    // First floor
    22: ['Medical room', 50, 4, 60], 18: ['Arcade', 113, 4, 80],
    13: ['Statue hall', 70, 5, 80],
    14: ['Art studio', 7, 6, 40], 11: ['Upstairs hall', 50, 6, 80], 17: ['Music room', 133, 6, 58],
    // Ground floor and grounds
    30: ['Laboratory', 127, 8, 80], 51: ['Meteor room', 210, 8, 60], 16: ['Garage', 273, 8, 50],
    6: ['Back yard', 263, 9, 70],
    7: ['Kitchen', 50, 10, 80], 37: ['Dining room', 133, 10, 120], 36: ['Pantry', 256, 10, 40],
    2: ['Swimming pool', 299, 10, 40],
    10: ['Front hall', 50, 11, 80], 3: ['Living room', 133, 11, 80], 5: ['Library', 216, 11, 80],
    1: ['Front of the house', 0, 12, 120], 44: ['Street', 123, 12, 40],
    // Basement
    31: ['Periscope room', -42, 14, 52], 29: ['Under the house', 13, 14, 120],
    4: ['Dungeon', -47, 15, 80], 8: ['Basement', 36, 15, 82],
  };
  // The game shows the garage from the gate as a room of its own.
  const SAME_PLACE = { 52: 16 };
  const FLOORS = [['Top floor', 0, 2], ['First floor', 4, 6], ['Ground floor', 8, 12], ['Basement', 14, 15]];
  // Which rooms have a door between them, from the game's own scripts.
  // Stairs, ladders and hatches to another floor are not drawn.
  const DOORS = [
    [1, 10], [1, 44], [3, 5], [3, 10], [4, 8], [4, 31], [6, 2], [6, 16], [6, 36], [7, 10],
    [7, 37], [9, 19], [11, 13], [11, 14], [11, 17], [12, 23], [12, 38], [13, 18], [13, 22],
    [15, 27], [16, 51], [19, 38], [20, 21], [21, 38], [24, 25], [25, 38], [26, 38], [27, 28],
    [27, 38], [30, 51], [36, 37],
  ];
  const ROOM_H = 16 * 1.2;
  const ROW = ROOM_H + 5;              // a room's height and the space below it
  const FLOOR_GAP_ROWS = [3, 7, 13];   // rows between floors, drawn shorter
  const rowY = (row) => row * ROW - FLOOR_GAP_ROWS.filter((g) => g < row).length * (ROW - 8);
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const mapEl = document.getElementById('map');
  const mapSvg = document.getElementById('map-svg');
  const mapBtn = document.getElementById('map-btn');
  let mapState = { visited: [], kids: [] };
  const pictures = {};          // room -> data: URL of its picture
  let picturesAsked = false;

  const place = (room) => SAME_PLACE[room] || room;

  function roomBox(id) {
    const r = ROOMS[id];
    return r && { x: r[1], y: rowY(r[2]), w: r[3], h: ROOM_H };
  }

  function svg(tag, attrs, text) {
    const el = document.createElementNS(SVG_NS, tag);
    for (const k in attrs) el.setAttribute(k, attrs[k]);
    if (text !== undefined) el.textContent = text;
    return el;
  }

  // The line of a door between two rooms: straight across when they are
  // side by side or one above the other, slanted otherwise.
  function doorLine(a, b) {
    if (a.y === b.y) {
      const [l, r] = a.x < b.x ? [a, b] : [b, a];
      return [l.x + l.w, a.y + a.h / 2, r.x, a.y + a.h / 2];
    }
    const [t, u] = a.y < b.y ? [a, b] : [b, a];
    const lo = Math.max(t.x, u.x);
    const hi = Math.min(t.x + t.w, u.x + u.w);
    if (lo < hi) return [(lo + hi) / 2, t.y + t.h, (lo + hi) / 2, u.y];
    const x1 = Math.max(t.x + 2, Math.min(t.x + t.w - 2, u.x + u.w / 2));
    const x2 = Math.max(u.x + 2, Math.min(u.x + u.w - 2, x1));
    return [x1, t.y + t.h, x2, u.y];
  }

  // Pictures come as [count] then [room][w u16][h u16][length u32][PackBits].
  function onPictures(bytes) {
    let i = 2;
    for (let n = 0; n < bytes[1]; n++) {
      const room = bytes[i];
      const w = bytes[i + 1] | (bytes[i + 2] << 8);
      const h = bytes[i + 3] | (bytes[i + 4] << 8);
      const len = bytes[i + 5] | (bytes[i + 6] << 8) | (bytes[i + 7] << 16) | (bytes[i + 8] << 24);
      i += 9;
      const got = unpack(bytes.subarray(0, i + len), i);
      i += len;
      if (got !== w * h) continue;
      const c = document.createElement('canvas');
      c.width = w;
      c.height = h;
      const cx = c.getContext('2d');
      const img = cx.createImageData(w, h);
      const px = new Uint32Array(img.data.buffer);
      for (let k = 0; k < w * h; k++) px[k] = palette[unpacked[k]];
      cx.putImageData(img, 0, 0);
      pictures[room] = c.toDataURL();
    }
    drawMap();
  }

  function drawMap() {
    if (mapEl.hidden) return;
    mapSvg.textContent = '';
    const seen = new Set(mapState.visited.map(place).filter((r) => ROOMS[r]));
    const here = new Map();
    for (const k of mapState.kids) {
      const r = place(k.room);
      if (!ROOMS[r]) continue;
      seen.add(r);
      if (!here.has(r)) here.set(r, []);
      here.get(r).push(k);
    }

    for (const [name, top, bottom] of FLOORS) {
      const rooms = [...seen].filter((r) => ROOMS[r][2] >= top && ROOMS[r][2] <= bottom);
      if (!rooms.length) continue;
      const x = Math.min(...rooms.map((r) => ROOMS[r][1]));
      const y = rowY(Math.min(...rooms.map((r) => ROOMS[r][2])));
      mapSvg.appendChild(svg('text', { x, y: y - 1.5, class: 'floor' }, name));
    }

    for (const [a, b] of DOORS) {
      if (!seen.has(a) || !seen.has(b)) continue;
      const l = doorLine(roomBox(a), roomBox(b));
      mapSvg.appendChild(svg('line', { x1: l[0], y1: l[1], x2: l[2], y2: l[3], class: 'door' }));
    }

    for (const id of seen) {
      const box = roomBox(id);
      const kids = here.get(id) || [];
      const mine = kids.some((k) => k.you);
      const picture = pictures[id] || pictures[Object.keys(SAME_PLACE).find((k) => SAME_PLACE[k] === id)];
      if (picture) {
        mapSvg.appendChild(svg('image', { href: picture, x: box.x, y: box.y, width: box.w, height: box.h, preserveAspectRatio: 'none' }));
      }
      mapSvg.appendChild(svg('rect', { x: box.x, y: box.y, width: box.w, height: box.h, class: mine ? 'room mine' : picture ? 'room pictured' : 'room' }));
      const name = ROOMS[id][0];
      mapSvg.appendChild(svg('rect', { x: box.x, y: box.y, width: Math.min(box.w, name.length * 2.1 + 2), height: 4.6, class: 'label' }));
      mapSvg.appendChild(svg('text', { x: box.x + 1, y: box.y + 3.5, class: 'name' }, name));
      // Each kid as a dot with an initial; yours stands out. More than
      // fit are counted.
      const fit = Math.max(1, Math.floor((box.w - 1) / 6));
      kids.sort((p, q) => q.you - p.you);
      kids.slice(0, kids.length > fit ? fit - 1 : fit).forEach((k, i) => {
        const cx = box.x + 3.5 + i * 6;
        const cy = box.y + box.h - 3.5;
        const g = svg('g', { class: k.you ? 'kid you' : 'kid' });
        g.appendChild(svg('title', {}, k.name + (k.you ? ' (you)' : '')));
        g.appendChild(svg('circle', { cx, cy, r: 2.7 }));
        g.appendChild(svg('text', { x: cx, y: cy + 1.25 }, k.name[0]));
        mapSvg.appendChild(g);
      });
      if (kids.length > fit) {
        mapSvg.appendChild(svg('text', { x: box.x + 1.5 + (fit - 1) * 6, y: box.y + box.h - 2.2, class: 'more' }, '+' + (kids.length - fit + 1)));
      }
    }

    // Show the part of the house that is known, not too close up.
    let x1 = Infinity, y1 = Infinity, x2 = -Infinity, y2 = -Infinity;
    for (const id of seen) {
      const b = roomBox(id);
      x1 = Math.min(x1, b.x); y1 = Math.min(y1, b.y - 6);
      x2 = Math.max(x2, b.x + b.w); y2 = Math.max(y2, b.y + b.h);
    }
    if (x1 === Infinity) { x1 = 0; y1 = 0; x2 = 300; y2 = rowY(16); }
    const w = Math.max(x2 - x1 + 6, 140);
    const h = Math.max(y2 - y1 + 6, 60);
    mapSvg.setAttribute('viewBox', [(x1 + x2 - w) / 2, (y1 + y2 - h) / 2, w, h].join(' '));

    // Who is where, in words, for those who cannot tell the dots apart.
    const list = document.getElementById('map-who');
    list.textContent = '';
    const byRoom = new Map();
    for (const k of mapState.kids) {
      const r = place(k.room);
      const where = ROOMS[r] ? ROOMS[r][0] : 'Somewhere else';
      if (!byRoom.has(where)) byRoom.set(where, []);
      byRoom.get(where).push(k);
    }
    for (const [where, kids] of byRoom) {
      kids.sort((p, q) => q.you - p.you);
      const li = document.createElement('li');
      li.textContent = where + ': ' + kids.map((k) => (k.you ? 'you (' + k.name + ')' : k.name)).join(', ');
      if (kids[0].you) li.className = 'you';
      list.appendChild(li);
    }
  }

  function toggleMap(show) {
    mapEl.hidden = show === undefined ? !mapEl.hidden : !show;
    mapBtn.setAttribute('aria-pressed', String(!mapEl.hidden));
    // The pictures are only fetched once somebody looks at the map.
    if (!mapEl.hidden && !picturesAsked && ws && ws.readyState === 1) {
      picturesAsked = true;
      ws.send(JSON.stringify({ type: 'pictures' }));
    }
    drawMap();
  }

  mapBtn.addEventListener('click', () => toggleMap());
  mapEl.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    toggleMap(false);
  });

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
    if (e.key === 'Tab' || (e.key === 'Escape' && !mapEl.hidden)) {
      e.preventDefault();
      toggleMap(e.key === 'Tab' ? undefined : false);
      return;
    }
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
    picturesAsked = false;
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
          picturesAsked = false;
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
        } else if (msg.type === 'map') {
          mapState = msg;
          drawMap();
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
      if (bytes[0] === MSG_ROOMS) onPictures(bytes);
      else if (bytes[0] === MSG_FRAME) onFrame(bytes);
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
