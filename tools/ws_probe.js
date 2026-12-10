'use strict';

// Connect one or more fake browsers to the web server and report what they see.
// Usage: node ws_probe.js <url> <kid>[,<kid>...] [seconds]

const path = require('path');
const WebSocket = require(path.join(__dirname, '..', 'server', 'node_modules', 'ws'));

const url = process.argv[2] || 'ws://localhost:8080/ws';
const kids = (process.argv[3] || '3').split(',').map(Number);
const seconds = Number(process.argv[4] || 4);

for (const kid of kids) {
  const ws = new WebSocket(url);
  const stats = { frames: 0, bytes: 0, key: 0, palette: 0, audio: 0, audioBytes: 0 };
  let asked = false;
  ws.on('message', (data, isBinary) => {
    if (!isBinary) {
      const msg = JSON.parse(data.toString());
      if (msg.type === 'lobby') {
        console.log(`kid ${kid}: lobby ready=${msg.ready} taken=[${msg.kids.filter((k) => k.taken).map((k) => k.name)}]`);
        if (msg.ready && !asked) {
          asked = true;
          ws.send(JSON.stringify({ type: 'join', kid }));
        }
      } else {
        console.log(`kid ${kid}:`, JSON.stringify(msg));
        if (msg.type === 'joined') {
          // Click somewhere on the ground so that frames keep changing.
          const b = Buffer.alloc(6);
          b[0] = 1;
          b.writeUInt16LE(40 + kid * 20, 1);
          b.writeUInt16LE(125, 3);
          b[5] = 1;
          setTimeout(() => ws.send(b), 500);
        }
      }
      return;
    }
    if (data[0] === 1) {
      stats.frames++;
      stats.bytes += data.length;
      if (data[3]) stats.key++;
    } else if (data[0] === 2) {
      stats.palette++;
    } else if (data[0] === 4) {
      stats.audio++;
      stats.audioBytes += data.length - 4;
    }
  });
  setTimeout(() => {
    console.log(`kid ${kid}: ${stats.frames} frames (${stats.key} key), ${stats.bytes} bytes, ${stats.palette} palettes, ${stats.audio} audio pieces (${stats.audioBytes} bytes)`);
    ws.close();
  }, seconds * 1000);
}
setTimeout(() => process.exit(0), seconds * 1000 + 500);
