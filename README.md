# Maniac Mansion Multiplayer

Play Maniac Mansion together in the browser. One server runs the game world;
everybody who opens the page picks a kid and walks around the same mansion at
the same time. There can be several games side by side, and a game can allow
several players to pick the same kid (Bernard, Bernard 2, Bernard 3, ...).

This is a standalone project. It contains its own engine, written in Rust,
for exactly one game: the enhanced DOS version of Maniac Mansion. **The game
itself is not included**: you need your own copy of its data files.

## What you need

- **The game's data files**: `00.LFL` to `53.LFL` from the *enhanced* DOS
  version of Maniac Mansion (the 16-colour one, "V2"). Other versions (the
  original low-resolution DOS version, C64, NES, Amiga...) will not work.
  Put the files in one directory; the examples below call it `mansiond/`.
- Either **Docker**, or **Rust 1.76 or newer** to build from source.
- A modern browser for each player.

## Run it with Docker

A ready-made image is published at
`ghcr.io/janezkranjc/maniac-mansion-multiplayer` (for x86-64 and ARM64). It
contains the server and the engine, **not the game**: the container reads the
game's files from `/game`, which you bind mount from a directory of your own.

1. Put the game's files in a directory on the machine that will run it, for
   example `/srv/mansion/game`, so that it holds `00.LFL`, `01.LFL`, ...
   `53.LFL` directly (not in a subdirectory). The file names may be upper or
   lower case. The container only reads them and runs as user 10001, so the
   files must be readable by everybody (`chmod -R a+rX /srv/mansion/game`).

2. Start it:

   ```sh
   docker run -d --name mansion --restart unless-stopped \
     -p 8080:8080 \
     -v /srv/mansion/game:/game:ro \
     --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges \
     ghcr.io/janezkranjc/maniac-mansion-multiplayer:latest
   ```

   The part before the colon in `-v` is your directory; `/game` and `:ro`
   (read-only) stay as they are.

3. Open <http://localhost:8080> (or the machine's address). `docker logs
   mansion` should end in "world ready". If it says the engine keeps
   exiting, the files are not where the container looks for them or cannot
   be read.

With Docker Compose, use the `docker-compose.yml` in this repository: put the
game's files in a `game` directory next to it and run `docker compose up -d`.

```yaml
services:
  mansion:
    image: ghcr.io/janezkranjc/maniac-mansion-multiplayer:latest
    restart: unless-stopped
    ports:
      - "8080:8080"
    volumes:
      - ./game:/game:ro
    read_only: true
    tmpfs:
      - /tmp
    cap_drop:
      - ALL
    security_opt:
      - no-new-privileges:true
```

Settings from the table below go under `environment:` (or `-e NAME=value`
with `docker run`). To update: `docker compose pull && docker compose up -d`.

Tags: `latest` follows the main branch; releases are tagged with their
version (`1.2.3`, `1.2`).

To build the image yourself instead:

```sh
docker build -t mansion .
docker run --rm -p 8080:8080 -v "$PWD/mansiond:/game:ro" mansion
```

## Run it from source

```sh
(cd engine-rs && cargo build --release)
(cd server-rs && cargo build --release)

MANSION_GAME_DIR="$PWD/mansiond" ./server-rs/target/release/mansion-server
```

Then open <http://localhost:8080>.

By default the server looks for the engine in
`engine-rs/target/release/mansion-engine` and for the game in `mansiond/`,
both next to `server-rs/`, so if you keep that layout no settings are needed.

## Playing

- The first page lists the games. Join the standing one, or start your own
  and choose whether several players may pick the same kid, and whether it
  is an **Edna mode** game. A game started
  with a password (shown with a lock) lets in only those who type it.
- Pick a kid. You arrive in front of the mansion.
- It plays like the original: click a verb, then a thing. A sentence needs a
  second click to be carried out.
- **Talk** lets your kid say a line you type; the others in the room see it.
  Swear words, there and in game names, come out as `#$&*!`.
- `.` skips a line of dialogue. The **Sound** button switches sound on and off.
- On a phone or tablet, tap where you would click; **Skip line** stands in
  for `.`.
- **Tab** (or the **Map** button) shows a map of the rooms the players have
  been in, drawn from the game's own pictures, with every player's kid on it.
- Cutscenes are watched by everybody in the game.
- When a player leaves or their kid dies, what they carried waits in a
  package in front of the mansion for anybody to pick up (or open).
- When the game is won or lost, the world starts again.
- In an Edna mode game one player can be **Nurse Edna** instead of a kid.
  She starts by the fridge in the kitchen, can do anything a kid can but pick
  things up, and has **Capture**: choose it and click a kid, and she takes
  them to the dungeon, then goes back to her room. Weird Ed leaves her alone
  and the Green Tentacle lets her by. Edna and the kids do not see each
  other on the map.

## Settings

All settings are environment variables of the server.

| Variable | Default | Meaning |
|---|---|---|
| `HOST` | `127.0.0.1` (`0.0.0.0` in the Docker image) | Address to listen on |
| `PORT` | `8080` | Port to listen on |
| `MANSION_GAME_DIR` | `mansiond/` next to `server-rs/` (`/game` in Docker) | Where the game's data files are |
| `MANSION_ENGINE` | `engine-rs/target/release/mansion-engine` | The engine binary |
| `ALLOWED_ORIGINS` | none | Extra origins (comma separated) allowed to connect, besides the page's own |
| `TRUST_PROXY` | off | Set to `1` behind a reverse proxy that sets `X-Forwarded-For` |
| `MAX_CONNECTIONS` | `64` | Browsers connected at once |
| `MAX_CONNECTIONS_PER_IP` | `8` | ... from one address |
| `MAX_GAMES` | `6` | Games open at once, the standing one included |
| `MAX_GAMES_PER_ADDRESS` | `2` | Games one address may have open at once |
| `WATCH_LIMIT_MINUTES` | `30` | Somebody who only watches, without a kid, is disconnected after this long |
| `EMPTY_GAME_MINUTES` | `5` | A game nobody is in is closed after this long |
| `RESET_ABANDONED_MINUTES` | `10` | A world that was played in starts over when nobody has had a kid in it for this long |
| `IDLE_KICK_MINUTES` | `10` | A player who does nothing gives their kid back |
| `MAX_PLAYERS_UNLIMITED` | `32` | Players in a "several players per kid" game (at most 32) |

## Putting it on the internet

- The server speaks plain HTTP and WebSocket. Put a reverse proxy that does
  TLS in front of it (it must pass WebSocket upgrades on `/ws`), and set
  `TRUST_PROXY=1` so that the per-address limits see the real addresses.
- Outside Docker it listens on `127.0.0.1` only unless you set `HOST`.
- There are no accounts: anybody who can reach the page can play.
- Have the proxy send a `Strict-Transport-Security` header; the server cannot
  know it is behind TLS.
- `node tools/live_check.js <host>` checks a deployed server from outside.
- The server streams the game's pictures and sound to whoever connects.
  Whether you may do that publicly with your copy of the game is for you to
  find out; the game belongs to its rights holders.

## How it is put together

```
browser  <-- WebSocket -->  server-rs  <-- pipes -->  engine-rs (one per game)
```

- `engine-rs/` — the engine. One process simulates one world for all its
  players and sends each of them their own view. It takes the game directory
  as its only argument, reads commands on stdin and writes frames, sound and
  events to file descriptor 3.
- `server-rs/` — the web server. It serves the page, keeps the list of
  games, starts an engine for each and relays between engines and browsers.
- `server/public/` — the page (compiled into the server binary).
- `tools/` — test scripts. They need Python 3; the ones ending in `.js` need
  Node and `npm install` in `server/`.

Some checks, run from the repository root with both crates built:

```sh
python3 tools/win_police.py     # plays the game through to one of its endings
python3 tools/dupes_check.py    # several players on one kid
python3 tools/timers_check.py   # a room keeps its pace as players come and go
node tools/games_check.js       # needs a server: see the top of the file
node tools/mobile_check.js      # on a phone, taps land where the finger is (needs a server)
node tools/map_check.js         # the map (needs a server)
python3 tools/edna_check.py     # Edna mode
node tools/edna_map_check.js    # Edna mode in the lobby and on the map (needs a server)
```

## Licence

GNU General Public License, version 3 or later: see `LICENSE`.

The engine in `engine-rs/` is derived from [ScummVM](https://www.scummvm.org/)'s
SCUMM engine, which is under the same licence. This project is not part of
ScummVM and not affiliated with it.

Maniac Mansion is the property of its rights holders. This project contains
none of the game's data.
