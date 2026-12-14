//! One game: a world, the people looking at it, and who plays which kid.

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::proto::*;
use crate::{config, log, Out, Tx};

/// Input is dropped while this many commands are waiting for the engine.
pub const ENGINE_QUEUE: usize = 512;
/// Mouse moves and key presses are dropped earlier than that; joins and
/// leaves use the rest.
const ENGINE_QUEUE_DROPPABLE: usize = 256;

pub struct EngineHandle {
    pub tx: SyncSender<Vec<u8>>,
    pub pid: i32,
    pub queued: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

/// Somebody connected to this game: in its lobby or playing.
pub struct Member {
    pub tx: Tx,
    pub player: Option<usize>,
    pub kid: u8,
    /// Which of the players of that kid this is: 1 for the first.
    pub number: usize,
    pub joined: bool,
    /// The last frame this browser was actually sent.
    pub prev: Option<Vec<u8>>,
    pub last_cursor: i16,
    pub room: u8,
    pub last_input: Instant,
    /// Has opened the map, so is sent the pictures of the rooms.
    pub wants_pictures: bool,
}

pub struct GameState {
    pub engine: Option<EngineHandle>,
    pub ready: bool,
    pub palette: Option<Vec<u8>>,
    /// The game's own kid selection screen, as drawn by the engine.
    pub lobby_frame: Option<Vec<u8>>,
    /// Where each kid's portrait is on that screen.
    pub portraits: Vec<Value>,
    /// Index is the engine's player number.
    pub slots: Vec<Option<u64>>,
    pub members: HashMap<u64, Member>,
    pub empty_since: Option<Instant>,
    /// Somebody has played in this world since it started.
    pub played: bool,
    /// Since when nobody has had a kid in it.
    pub unplayed_since: Option<Instant>,
    /// For the map: rooms the players' kids have been in, and the room of
    /// each player's kid, as (engine player number, room).
    pub visited: Vec<u64>,
    pub kid_rooms: Vec<(usize, u64)>,
    /// Edna and the kids do not share what they know: the rooms each side
    /// has been in.
    pub kids_visited: std::collections::BTreeSet<u64>,
    pub edna_visited: std::collections::BTreeSet<u64>,
    /// Each room's picture as it goes into a MSG_ROOMS message.
    pub pictures: std::collections::BTreeMap<u8, Vec<u8>>,
}

pub struct Game {
    pub id: String,
    pub name: String,
    /// Several players may play the same kid.
    pub dupes: bool,
    /// One player may be Nurse Edna.
    pub edna: bool,
    pub max_players: usize,
    /// Never closed for being empty.
    pub permanent: bool,
    /// The address that started it.
    pub creator: String,
    /// Only those who know it may come in.
    password: Option<String>,
    pub closed: AtomicBool,
    pub state: Mutex<GameState>,
}

fn random_id() -> String {
    let mut bytes = [0u8; 6];
    let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_ok();
    if !ok {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        bytes.copy_from_slice(&t.to_le_bytes()[..6]);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What the others call a player: "Bernard", and "Bernard 2" for the
/// second player of the same kid.
fn player_name(kid: u8, number: usize) -> String {
    let name = if kid == EDNA { "Nurse Edna" } else { KIDS.iter().find(|&&(k, _)| k == kid).map(|&(_, n)| n).unwrap_or("A player") };
    if number > 1 {
        format!("{name} {number}")
    } else {
        name.to_string()
    }
}

fn send(m: &Member, out: Out) -> bool {
    m.tx.try_send(out).is_ok()
}

impl Game {
    pub fn new(name: &str, dupes: bool, edna: bool, permanent: bool, creator: &str, password: Option<String>) -> Game {
        let max_players = if dupes { config().max_players_unlimited } else { KIDS.len() + edna as usize };
        Game {
            id: random_id(),
            name: name.to_string(),
            dupes,
            edna,
            max_players,
            permanent,
            creator: creator.to_string(),
            password,
            closed: AtomicBool::new(false),
            state: Mutex::new(GameState {
                engine: None,
                ready: false,
                palette: None,
                lobby_frame: None,
                portraits: Vec::new(),
                slots: vec![None; max_players],
                members: HashMap::new(),
                empty_since: Some(Instant::now()),
                played: false,
                unplayed_since: None,
                visited: Vec::new(),
                kid_rooms: Vec::new(),
                kids_visited: Default::default(),
                edna_visited: Default::default(),
                pictures: std::collections::BTreeMap::new(),
            }),
        }
    }

    pub fn is_locked(&self) -> bool {
        self.password.is_some()
    }

    /// Whether `tried` is the password. Takes as long whatever it is.
    pub fn opens_with(&self, tried: &str) -> bool {
        let Some(pw) = &self.password else { return true };
        let (a, b) = (pw.as_bytes(), tried.trim().as_bytes());
        let mut diff = a.len() ^ b.len();
        for i in 0..a.len().max(b.len()) {
            diff |= (a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0)) as usize;
        }
        diff == 0
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// One line of the list of games.
    pub fn summary(&self) -> Value {
        let st = self.state.lock().unwrap();
        json!({
            "id": self.id,
            "name": self.name,
            "dupes": self.dupes,
            "edna": self.edna,
            "locked": self.is_locked(),
            "players": st.slots.iter().filter(|s| s.is_some()).count(),
            "max": self.max_players,
        })
    }

    pub fn empty_for(&self, d: Duration) -> bool {
        let st = self.state.lock().unwrap();
        st.members.is_empty() && st.empty_since.map(|t| t.elapsed() >= d).unwrap_or(false)
    }

    fn lobby_json(&self, st: &GameState) -> String {
        let taken: Vec<u8> = st
            .slots
            .iter()
            .filter_map(|s| s.and_then(|id| st.members.get(&id)).map(|m| m.kid))
            .collect();
        let players = st.slots.iter().filter(|s| s.is_some()).count();
        let full = players >= self.max_players;
        let kids: Vec<Value> = KIDS
            .iter()
            .map(|&(id, name)| {
                let rect = st.portraits.iter().find(|p| p.get("kid").and_then(Value::as_u64) == Some(id as u64));
                json!({
                    "id": id,
                    "name": name,
                    // With several players per kid, a kid is only out of
                    // reach when the game is full.
                    "taken": if self.dupes { full } else { taken.contains(&id) },
                    "playing": taken.iter().filter(|&&k| k == id).count(),
                    "dead": false,
                    "rect": rect.cloned().unwrap_or(Value::Null),
                })
            })
            .collect();
        // Nurse Edna, for one player, after the kids.
        let mut kids = kids;
        if self.edna {
            kids.push(json!({
                "id": EDNA,
                "name": "Nurse Edna",
                "taken": taken.contains(&EDNA) || full,
                "playing": taken.iter().filter(|&&k| k == EDNA).count(),
                "dead": false,
                "rect": st.portraits.iter().find(|p| p.get("kid").and_then(Value::as_u64) == Some(EDNA as u64)).cloned().unwrap_or(Value::Null),
            }));
        }
        json!({
            "type": "lobby",
            "ready": st.ready,
            "game": { "id": self.id, "name": self.name, "dupes": self.dupes, "edna": self.edna, "max": self.max_players },
            "players": players,
            "kids": kids,
        })
        .to_string()
    }

    fn send_lobby(&self, st: &GameState, m: &Member) {
        send(m, Out::Text(self.lobby_json(st)));
        if let Some(p) = &st.palette {
            send(m, Out::Binary(p.clone()));
        }
        if let Some(f) = &st.lobby_frame {
            send(m, Out::Binary(f.clone()));
        }
    }

    /// The map as one player sees it: where every player's kid is, which
    /// one is theirs, and the rooms that have been visited.
    /// The kids do not see Edna on it, nor where only she has been; Edna
    /// sees only herself and the rooms she has been in.
    fn map_json(&self, st: &GameState, to: u64) -> String {
        let edna_looks = st.members.get(&to).map(|m| m.kid == EDNA).unwrap_or(false);
        let kids: Vec<Value> = st
            .kid_rooms
            .iter()
            .filter_map(|&(p, room)| {
                let id = st.slots.get(p).copied().flatten()?;
                let m = st.members.get(&id).filter(|m| m.joined)?;
                if (m.kid == EDNA) != edna_looks {
                    return None;
                }
                Some(json!({ "name": player_name(m.kid, m.number), "kid": m.kid, "room": room, "you": id == to }))
            })
            .collect();
        let visited = if edna_looks { &st.edna_visited } else { &st.kids_visited };
        json!({ "type": "map", "visited": visited, "kids": kids }).to_string()
    }

    /// The browser opened the map: send it every room picture there is,
    /// and the new ones from now on.
    pub fn send_pictures(&self, id: u64) {
        let mut st = self.state.lock().unwrap();
        let Some(m) = st.members.get_mut(&id) else { return };
        if m.wants_pictures {
            return;
        }
        m.wants_pictures = true;
        let st = &*st;
        let mut out = vec![MSG_ROOMS, st.pictures.len() as u8];
        for p in st.pictures.values() {
            out.extend_from_slice(p);
        }
        if let Some(m) = st.members.get(&id) {
            send(m, Out::Binary(out));
        }
    }

    fn broadcast_map(&self, st: &GameState) {
        for (&id, m) in &st.members {
            if m.joined {
                send(m, Out::Text(self.map_json(st, id)));
            }
        }
    }

    fn broadcast_lobby(&self, st: &GameState) {
        let text = self.lobby_json(st);
        for m in st.members.values() {
            if !m.joined {
                send(m, Out::Text(text.clone()));
            }
        }
    }

    /// Tell everybody else in this game, playing or still choosing, that
    /// a player came or went.
    fn notify(&self, st: &GameState, except: u64, event: &str, kid: u8, number: usize) {
        let text = json!({ "type": "notice", "event": event, "kid": kid, "name": player_name(kid, number) }).to_string();
        for (&id, m) in &st.members {
            if id != except {
                send(m, Out::Text(text.clone()));
            }
        }
    }

    /// Commands that only matter now (mouse, keys) are dropped when the
    /// engine is not keeping up; joins and leaves get more room.
    fn engine_write(&self, st: &GameState, buf: Vec<u8>, droppable: bool) {
        let Some(e) = &st.engine else { return };
        if droppable && e.queued.load(Ordering::Relaxed) > ENGINE_QUEUE_DROPPABLE {
            return;
        }
        e.queued.fetch_add(1, Ordering::Relaxed);
        match e.tx.try_send(buf) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                // The engine has stopped reading: it is stuck. Start over.
                e.queued.fetch_sub(1, Ordering::Relaxed);
                log(&format!("game {}: engine is not reading its input; restarting it", self.id));
                unsafe { libc::kill(e.pid, libc::SIGKILL) };
            }
            Err(TrySendError::Disconnected(_)) => {
                e.queued.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }

    // --- People coming and going ------------------------------------------

    /// A browser starts looking at this game's kid selection screen.
    pub fn enter(&self, id: u64, tx: Tx) {
        let mut st = self.state.lock().unwrap();
        let m = Member {
            tx,
            player: None,
            kid: 0,
            number: 1,
            joined: false,
            prev: None,
            last_cursor: -1,
            room: 0,
            last_input: Instant::now(),
            wants_pictures: false,
        };
        send(
            &m,
            Out::Text(
                json!({ "type": "entered", "game": { "id": self.id, "name": self.name, "dupes": self.dupes, "edna": self.edna, "max": self.max_players } })
                    .to_string(),
            ),
        );
        self.send_lobby(&st, &m);
        st.members.insert(id, m);
        st.empty_since = None;
    }

    /// A browser goes away from this game. Returns true if a player left.
    pub fn exit(&self, id: u64) -> bool {
        let mut st = self.state.lock().unwrap();
        let was_playing = self.leave_locked(&mut st, id);
        st.members.remove(&id);
        if st.members.is_empty() {
            st.empty_since = Some(Instant::now());
        }
        was_playing
    }

    fn leave_locked(&self, st: &mut GameState, id: u64) -> bool {
        let Some(m) = st.members.get_mut(&id) else { return false };
        let Some(player) = m.player.take() else { return false };
        // Only somebody the others saw arrive is announced as leaving.
        let (was_joined, kid, number) = (m.joined, m.kid, m.number);
        m.joined = false;
        m.prev = None;
        st.slots[player] = None;
        self.engine_write(st, vec![b'L', player as u8], false);
        if was_joined {
            self.notify(st, id, "left", kid, number);
        }
        self.broadcast_lobby(st);
        true
    }

    /// Stop playing and go back to the kid selection screen.
    pub fn leave(&self, id: u64) -> bool {
        let mut st = self.state.lock().unwrap();
        let was_playing = self.leave_locked(&mut st, id);
        if let Some(m) = st.members.get(&id) {
            self.send_lobby(&st, m);
        }
        was_playing
    }

    /// A world that was played in and then left alone starts over: the
    /// next visitors should not find the doors open and the keys gone.
    /// Returns true if it was restarted.
    pub fn restart_if_abandoned(&self, after: Duration) -> bool {
        let mut st = self.state.lock().unwrap();
        if st.slots.iter().any(|s| s.is_some()) {
            st.unplayed_since = None;
            return false;
        }
        if !st.played {
            return false;
        }
        let since = *st.unplayed_since.get_or_insert_with(Instant::now);
        if since.elapsed() < after {
            return false;
        }
        st.played = false;
        st.unplayed_since = None;
        // The engine's keeper starts a fresh one when this one is gone.
        if let Some(e) = &st.engine {
            unsafe { libc::kill(e.pid, libc::SIGKILL) };
        }
        true
    }

    /// Whether this browser has a kid (or has asked for one).
    pub fn is_playing(&self, id: u64) -> bool {
        let st = self.state.lock().unwrap();
        st.members.get(&id).map(|m| m.player.is_some()).unwrap_or(false)
    }

    /// Whether a request for a kid would be looked at at all.
    pub fn can_join(&self, id: u64) -> bool {
        let st = self.state.lock().unwrap();
        st.ready && st.members.get(&id).map(|m| m.player.is_none()).unwrap_or(false)
    }

    /// Ask for a kid. The engine answers with "joined" or "rejected".
    pub fn join(&self, id: u64, kid: u8) {
        let mut st = self.state.lock().unwrap();
        let reject = |st: &GameState| {
            if let Some(m) = st.members.get(&id) {
                send(m, Out::Text(json!({ "type": "rejected" }).to_string()));
            }
        };
        let Some(m) = st.members.get(&id) else { return };
        if !st.ready || m.player.is_some() {
            return;
        }
        let edna = self.edna && kid == EDNA;
        if !edna && !KIDS.iter().any(|&(k, _)| k == kid) {
            return;
        }
        let kid_taken = st.slots.iter().any(|s| s.and_then(|c| st.members.get(&c)).map(|m| m.kid) == Some(kid));
        if (!self.dupes || edna) && kid_taken {
            reject(&st);
            return;
        }
        let Some(player) = st.slots.iter().position(|s| s.is_none()) else {
            reject(&st);
            return;
        };
        // The lowest number nobody playing this kid has.
        let numbers: Vec<usize> = st
            .slots
            .iter()
            .filter_map(|s| s.and_then(|c| st.members.get(&c)))
            .filter(|m| m.kid == kid)
            .map(|m| m.number)
            .collect();
        let number = (1..).find(|n| !numbers.contains(n)).unwrap();
        st.slots[player] = Some(id);
        let m = st.members.get_mut(&id).unwrap();
        m.player = Some(player);
        m.kid = kid;
        m.number = number;
        m.joined = false;
        m.last_input = Instant::now();
        self.engine_write(&st, vec![b'J', player as u8, kid], false);
        self.broadcast_lobby(&st);
    }

    pub fn say(&self, id: u64, text: &str) {
        let mut st = self.state.lock().unwrap();
        let Some(m) = st.members.get_mut(&id) else { return };
        let (Some(player), true) = (m.player, m.joined) else { return };
        let bytes = clean_say(text);
        if bytes.is_empty() {
            return;
        }
        m.last_input = Instant::now();
        let mut cmd = vec![b'T', player as u8, bytes.len() as u8];
        cmd.extend_from_slice(&bytes);
        self.engine_write(&st, cmd, false);
    }

    /// Browser input: `[1][x u16][y u16][buttons]` mouse, `[2][key]` key press.
    pub fn input(&self, id: u64, buf: &[u8]) {
        let mut st = self.state.lock().unwrap();
        let Some(m) = st.members.get_mut(&id) else { return };
        let (Some(player), true) = (m.player, m.joined) else { return };
        if buf.len() >= 6 && buf[0] == 1 {
            let x = (u16::from_le_bytes([buf[1], buf[2]]) as usize).min(WIDTH - 1) as u16;
            let y = (u16::from_le_bytes([buf[3], buf[4]]) as usize).min(HEIGHT - 1) as u16;
            let click = buf[5] & 1; // left button only
            if click != 0 {
                m.last_input = Instant::now();
            }
            let mut cmd = vec![b'M', player as u8];
            cmd.extend_from_slice(&x.to_le_bytes());
            cmd.extend_from_slice(&y.to_le_bytes());
            cmd.push(click);
            self.engine_write(&st, cmd, click == 0);
        } else if buf.len() >= 2 && buf[0] == 2 {
            if !key_allowed(buf[1]) {
                return;
            }
            m.last_input = Instant::now();
            self.engine_write(&st, vec![b'K', player as u8, buf[1]], true);
        }
    }

    /// Take the kid back from a player who has stopped playing.
    pub fn kick_if_idle(&self, id: u64) -> bool {
        let mut st = self.state.lock().unwrap();
        let idle = st
            .members
            .get(&id)
            .map(|m| m.player.is_some() && m.last_input.elapsed() > config().idle_kick)
            .unwrap_or(false);
        if !idle {
            return false;
        }
        self.leave_locked(&mut st, id);
        if let Some(m) = st.members.get(&id) {
            send(
                m,
                Out::Text(json!({ "type": "kicked", "reason": "You were away for a while, so your kid is free again." }).to_string()),
            );
            self.send_lobby(&st, m);
        }
        true
    }

    // --- The engine talking -------------------------------------------------

    pub fn engine_started(&self, handle: EngineHandle) {
        let mut st = self.state.lock().unwrap();
        st.engine = Some(handle);
        st.ready = false;
        st.played = false;
        st.unplayed_since = None;
        st.palette = None;
        st.lobby_frame = None;
        st.portraits.clear();
    }

    /// The world is gone: everybody goes back to the lobby of a new one.
    pub fn engine_exited(&self) -> bool {
        let mut st = self.state.lock().unwrap();
        st.engine = None;
        st.ready = false;
        let mut any = false;
        for slot in st.slots.iter_mut() {
            any |= slot.take().is_some();
        }
        for m in st.members.values_mut() {
            if m.player.take().is_some() {
                m.joined = false;
                m.prev = None;
                send(m, Out::Text(json!({ "type": "kicked", "reason": "The world was restarted." }).to_string()));
            }
        }
        self.broadcast_lobby(&st);
        any
    }

    /// Returns true if the number of players changed.
    pub fn engine_message(&self, msg: &[u8]) -> bool {
        if msg.is_empty() {
            return false;
        }
        let mut st = self.state.lock().unwrap();
        match msg[0] {
            b'E' => {
                let Ok(ev) = serde_json::from_slice::<Value>(&msg[1..]) else { return false };
                return self.engine_event(&mut st, &ev);
            }
            b'R' if msg.len() >= 6 => {
                // A room's whole background: [room][width u16][height u16] + pixels.
                let (room, w, h) = (msg[1], u16::from_le_bytes([msg[2], msg[3]]) as usize, u16::from_le_bytes([msg[4], msg[5]]) as usize);
                let pixels = &msg[6..];
                if w == 0 || h == 0 || pixels.len() != w * h {
                    return false;
                }
                let mut packed = Vec::new();
                pack_bits(pixels, &mut packed);
                let mut entry = vec![room];
                entry.extend_from_slice(&msg[2..6]);
                entry.extend_from_slice(&(packed.len() as u32).to_le_bytes());
                entry.extend_from_slice(&packed);
                let mut one = vec![MSG_ROOMS, 1];
                one.extend_from_slice(&entry);
                for m in st.members.values() {
                    if m.wants_pictures {
                        send(m, Out::Binary(one.clone()));
                    }
                }
                st.pictures.insert(room, entry);
            }
            b'P' => {
                let mut p = Vec::with_capacity(msg.len());
                p.push(MSG_PALETTE);
                p.extend_from_slice(&msg[1..]);
                for m in st.members.values() {
                    send(m, Out::Binary(p.clone()));
                }
                st.palette = Some(p);
            }
            b'F' if msg.len() >= 5 + FRAME_BYTES => {
                let frame = &msg[5..5 + FRAME_BYTES];
                if msg[1] == LOBBY_FRAME {
                    let mut f = Vec::with_capacity(1 + FRAME_BYTES);
                    f.push(MSG_LOBBY);
                    f.extend_from_slice(frame);
                    for m in st.members.values() {
                        if !m.joined {
                            send(m, Out::Binary(f.clone()));
                        }
                    }
                    st.lobby_frame = Some(f);
                } else {
                    let Some(id) = st.slots.get(msg[1] as usize).copied().flatten() else { return false };
                    let Some(m) = st.members.get_mut(&id) else { return false };
                    if !m.joined {
                        return false;
                    }
                    let (cursor, room) = (msg[2], msg[3]);
                    m.room = room;
                    let cursor_changed = m.last_cursor != cursor as i16;
                    if let Some(out) = frame_message(frame, m.prev.as_deref(), cursor, room, cursor_changed) {
                        // A slow connection just misses this frame; deltas are
                        // always taken against what was actually sent.
                        if send(m, Out::Binary(out)) {
                            match &mut m.prev {
                                Some(p) => p.copy_from_slice(frame),
                                None => m.prev = Some(frame.to_vec()),
                            }
                            m.last_cursor = cursor as i16;
                        }
                    }
                }
            }
            b'A' if msg.len() >= 6 => {
                // [room][rate u16] + 16 bit mono samples. A sound is heard by
                // the players looking at the room it was made in; room 0
                // means everybody (cutscenes).
                let room = msg[1];
                let mut out = Vec::with_capacity(msg.len());
                out.extend_from_slice(&[MSG_AUDIO, msg[2], msg[3], 0]);
                out.extend_from_slice(&msg[4..]);
                for id in st.slots.iter().flatten() {
                    if let Some(m) = st.members.get(id) {
                        if m.joined && (room == 0 || m.room == room) {
                            send(m, Out::Binary(out.clone()));
                        }
                    }
                }
            }
            _ => {}
        }
        false
    }

    fn engine_event(&self, st: &mut GameState, ev: &Value) -> bool {
        let name = ev.get("ev").and_then(Value::as_str).unwrap_or("");
        let player = ev.get("player").and_then(Value::as_u64).map(|p| p as usize);
        let kid = ev.get("kid").and_then(Value::as_u64).unwrap_or(0) as u8;
        let member_id = player.and_then(|p| st.slots.get(p).copied().flatten());
        match name {
            "ready" => {
                log(&format!("game {}: world ready", self.id));
                st.ready = true;
                st.visited.clear();
                st.kid_rooms.clear();
                st.kids_visited.clear();
                st.edna_visited.clear();
                st.portraits = ev.get("portraits").and_then(Value::as_array).cloned().unwrap_or_default();
                self.broadcast_lobby(st);
                false
            }
            "joined" => {
                let palette = st.palette.clone();
                let Some(m) = member_id.and_then(|id| st.members.get_mut(&id)) else { return false };
                // An answer meant for somebody who had this slot before.
                if m.kid != kid {
                    return false;
                }
                m.joined = true;
                m.prev = None;
                m.last_input = Instant::now();
                // The engine says which of the players of this kid this is.
                if let Some(n) = ev.get("n").and_then(Value::as_u64) {
                    m.number = n as usize;
                }
                let number = m.number;
                send(m, Out::Text(json!({ "type": "joined", "kid": kid, "name": player_name(kid, number) }).to_string()));
                if let Some(p) = palette {
                    send(m, Out::Binary(p));
                }
                if let Some(id) = member_id {
                    self.notify(st, id, "joined", kid, number);
                    if let Some(m) = st.members.get(&id) {
                        send(m, Out::Text(self.map_json(st, id)));
                    }
                }
                st.played = true;
                self.broadcast_lobby(st);
                true
            }
            "rejected" => {
                let (Some(p), Some(id)) = (player, member_id) else { return false };
                st.slots[p] = None;
                if let Some(m) = st.members.get_mut(&id) {
                    m.player = None;
                    m.joined = false;
                    send(m, Out::Text(json!({ "type": "rejected" }).to_string()));
                }
                self.broadcast_lobby(st);
                true
            }
            "died" => {
                let (Some(p), Some(id)) = (player, member_id) else { return false };
                if st.members.get(&id).map(|m| m.kid) != Some(kid) {
                    return false;
                }
                st.slots[p] = None;
                let number = st.members.get(&id).map(|m| m.number).unwrap_or(1);
                if let Some(m) = st.members.get_mut(&id) {
                    m.player = None;
                    m.joined = false;
                    m.prev = None;
                    send(
                        m,
                        Out::Text(json!({ "type": "kicked", "reason": "Your kid died. Pick a kid to keep playing." }).to_string()),
                    );
                }
                if let Some(m) = st.members.get(&id) {
                    self.send_lobby(st, m);
                }
                self.notify(st, id, "died", kid, number);
                self.broadcast_lobby(st);
                true
            }
            "talk" => {
                // The player clicked "Talk": ask their browser for a line to say.
                if let Some(m) = member_id.and_then(|id| st.members.get(&id)) {
                    if m.joined {
                        send(m, Out::Text(json!({ "type": "talk" }).to_string()));
                    }
                }
                false
            }
            "map" => {
                let list = |key: &str| ev.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
                st.visited = list("visited").iter().filter_map(Value::as_u64).collect();
                st.kid_rooms = list("players")
                    .iter()
                    .filter_map(|pr| Some((pr.get(0)?.as_u64()? as usize, pr.get(1)?.as_u64()?)))
                    .collect();
                for &(p, room) in &st.kid_rooms.clone() {
                    let kid = st.slots.get(p).copied().flatten().and_then(|id| st.members.get(&id)).map(|m| m.kid);
                    match kid {
                        Some(EDNA) => st.edna_visited.insert(room),
                        Some(_) => st.kids_visited.insert(room),
                        None => false,
                    };
                }
                self.broadcast_map(st);
                false
            }
            "reset" => {
                log(&format!("game {}: world reset requested by the game", self.id));
                false
            }
            _ => false,
        }
    }

    /// Stop the game for good and tell whoever is still there.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let st = self.state.lock().unwrap();
        if let Some(e) = &st.engine {
            unsafe { libc::kill(e.pid, libc::SIGKILL) };
        }
        for m in st.members.values() {
            send(m, Out::Text(json!({ "type": "closed" }).to_string()));
        }
    }
}
