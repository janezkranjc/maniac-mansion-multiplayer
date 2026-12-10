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

```sh
docker build -t mansion .

docker run --rm -p 8080:8080 \
  -v "$PWD/mansiond:/game:ro" \
  --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges \
  mansion
```

Then open <http://localhost:8080>. The image does not contain the game; it
reads it from the directory you mount at `/game`.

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
  and choose whether several players may pick the same kid.
- Pick a kid. You arrive in front of the mansion.
- It plays like the original: click a verb, then a thing. A sentence needs a
  second click to be carried out.
- **Talk** lets your kid say a line you type; the others in the room see it.
- `.` skips a line of dialogue. The **Sound** button switches sound on and off.
- Cutscenes are watched by everybody in the game.
- When a player leaves or their kid dies, what they carried waits in a
  package in front of the mansion for anybody to pick up.
- When the game is won or lost, the world starts again.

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
| `EMPTY_GAME_MINUTES` | `5` | A game nobody is in is closed after this long |
| `IDLE_KICK_MINUTES` | `10` | A player who does nothing gives their kid back |
| `MAX_PLAYERS_UNLIMITED` | `32` | Players in a "several players per kid" game (at most 32) |

## Putting it on the internet

- The server speaks plain HTTP and WebSocket. Put a reverse proxy that does
  TLS in front of it (it must pass WebSocket upgrades on `/ws`), and set
  `TRUST_PROXY=1` so that the per-address limits see the real addresses.
- Outside Docker it listens on `127.0.0.1` only unless you set `HOST`.
- There are no accounts: anybody who can reach the page can play.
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
node tools/games_check.js       # needs a server: see the top of the file
```

## Licence

GNU General Public License, version 3 or later: see `LICENSE`.

The engine in `engine-rs/` is derived from [ScummVM](https://www.scummvm.org/)'s
SCUMM engine, which is under the same licence. This project is not part of
ScummVM and not affiliated with it.

Maniac Mansion is the property of its rights holders. This project contains
none of the game's data.
