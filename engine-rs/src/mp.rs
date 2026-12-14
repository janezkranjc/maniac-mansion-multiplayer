//! The shared world: one engine, a view per player.
//!
//! The engine simulates one world. Every player has a context holding what
//! the engine normally keeps once (the room being looked at, the camera, the
//! verbs, the text on screen, pending input, the screen buffers); it is
//! swapped into the engine for that player's share of every tick. Commands
//! arrive on stdin; frames, sound and events leave on file descriptor 3.

use crate::*;
use std::io::Write;

pub const K_MP_MAX_PLAYERS: usize = 32;
const SHARED: i32 = -1;
const LOBBY_PLAYER: i32 = K_MP_MAX_PLAYERS as i32;
const LOBBY_FRAME: i32 = 255;
const FIRST_KID: i32 = 1;
const LAST_KID: i32 = 7;

/// Contexts that belong to no player live after the players' in `Mp::ctx`.
const CTX_LOBBY: usize = K_MP_MAX_PLAYERS;
const CTX_TEMPLATE: usize = K_MP_MAX_PLAYERS + 1;
const CTX_BLANK: usize = K_MP_MAX_PLAYERS + 2;
const NUM_CTX: usize = K_MP_MAX_PLAYERS + 3;

/// Where figures live in `Scumm::actors` while they are not behind one of
/// the kids' actor numbers: the game's own seven, a stand-in for each
/// number, and one for every player beyond the first of a kid.
pub const HOME_ORIG: usize = 32;
pub const HOME_SPARE: usize = 40;
pub const HOME_OWN: usize = 48;
pub const NUM_ACTOR_ENTRIES: usize = HOME_OWN + K_MP_MAX_PLAYERS;

// Scripts driving the interface; every player runs their own instance.
fn is_interface_script(n: i32) -> bool {
    n == 2 || n == 3 || n == 4 || n == 5 || n == 164 || n == 165
}

// The portraits on the game's own kid selection screen: (kid, object).
const LOBBY_PORTRAITS: [(i32, i32); 7] = [(3, 395), (1, 260), (4, 262), (6, 264), (5, 263), (2, 261), (7, 265)];

const VAR_DEATH_COUNT: usize = 97;
const VAR_DAVE_DEAD: usize = 115;
const VAR_KID_FROZEN_BITS: i32 = 2952;
const OBJ_FIRST_TOMBSTONE: i32 = 62;

// Things a departed player was carrying wait in a package outside the
// mansion. They are "owned" by an actor that never holds anything.
const PACKAGE_OWNER: i32 = 12;
const HELD_OWNER: i32 = 13; // kept safe for the other players of a kid while one of them dies
const ELSEWHERE_OWNER: i32 = 14; // carried by somebody who has no number in the view whose turn it is
const PACKAGE_X: i32 = 17; // where a kid stands to take it (script units)
const PACKAGE_Y: i32 = 61;
const PACKAGE_LEFT: i32 = 112; // where it is drawn (room pixels)
const PACKAGE_TOP: i32 = 110;
const PACKAGE_WIDTH: i32 = 16;
const PACKAGE_HEIGHT: i32 = 12;

const ROOM_SELECT: i32 = 45;
const ROOM_OUTSIDE: i32 = 44;
const ACTOR_SUIT: i32 = 8; // a kid wearing the radiation suit
const OBJ_SUIT: i32 = 269;
const VAR_SUIT_KID: usize = 116; // the kid inside the suit, for the game's scripts
const SCRIPT_LOSE_ENDING: i32 = 62;
const SCRIPT_WIN_ENDING: i32 = 63;
const WIN_ENDING_LOOP: u32 = 0x284; // script offsets of the "play again" loops
const LOSE_ENDING_LOOP: u32 = 0x1DC;
const VAR_PLAY_AGAIN: usize = 109;
const ENDING_HOLD: i32 = 60 * 25; // jiffies
const ROOM_PACKAGE: i32 = 1; // where the game's own package is delivered
const OBJ_PACKAGE: i32 = 57;
const SCRIPT_BOOT: i32 = 1;
const SCRIPT_ARRIVE: i32 = 131;
const SCRIPT_VERBS: i32 = 164;

const WIO_GLOBAL: u8 = 2;
const WIO_ROOM: i32 = 1;
const VERB_OPEN: i32 = 1;
const VERB_PICK_UP: i32 = 14;

// Edna mode: one player may be Nurse Edna.
const ACTOR_EDNA: i32 = 10;
const ROOM_KITCHEN: i32 = 7;
const ROOM_EDNA: i32 = 19;
/// Edna has every verb but Pick up; Capture takes its place.
const VERB_CAPTURE: i32 = 50;
/// What the game does with Edna on its own: wait by the fridge (152), catch
/// whoever comes into the kitchen (153), chase kids (36, 39), go back to her
/// room (38, 40).
const EDNA_AI_SCRIPTS: [i32; 6] = [36, 38, 39, 40, 152, 153];
const SCRIPT_EDNA_GOES_HOME: i32 = 38;
/// Cutscenes that move Edna about, which go on as in the game: the phone
/// call (35), taking a kid to the dungeon (37), arguing with Ed (140) and
/// hiding in the lab (170).
const EDNA_CUTSCENES: [i32; 4] = [35, 37, 140, 170];
const SCRIPT_CAPTURE: i32 = 37;
/// The Green Tentacle on the stairs, who will not let a kid by unfed.
const SCRIPT_TENTACLE_GUARD: i32 = 51;
/// Weird Ed: catching an intruder (88), taking them to the dungeon (89),
/// catching whoever touches his things (116). Whom he is after is Var[113].
const ED_CAPTURE_SCRIPTS: [i32; 3] = [88, 89, 116];
const ACTOR_ED: i32 = 11;
const VAR_ED_TARGET: usize = 113;
/// Edna on the selection screen, below the kids: her head and shoulders
/// at the size she is in the game.
const EDNA_FACE_SCALE: i32 = 1;
const EDNA_FACE_ROWS: i32 = 34;
const EDNA_FACE_TOP: i32 = 154;
const MAIN_SCREEN: usize = 0;
const VAR_CAPTURED_KID: usize = 73;
/// Bit variable base: a kid that is caught (frozen).
const BITVAR_CAUGHT: i32 = 2952;
const USERSTATE_IFACE_SENTENCE: u16 = 0x20;
const MAX_HELD_OBJECTS: usize = 1024;

/// A thing whose owner was changed for the length of a turn.
#[derive(Clone, Copy)]
struct Moved {
    obj: i32,
    owner: u8, // the kid it really belongs to
    shown: u8, // what this turn's scripts see instead
}

/// Everything the engine normally keeps once ("the current view") and which
/// every player needs a private copy of.
#[derive(Clone)]
pub struct MpContext {
    pub active: bool,
    pub kid: i32,      // the actor this player controls
    pub real_kid: i32, // the kid they picked (differs while wearing the radiation suit)
    /// This player's own figure: its home in `Scumm::actors`. With one
    /// player per kid it is the game's own actor; further players of the
    /// same kid get their own.
    pub body: Option<usize>,
    pub body_owned: bool,
    pub walked_tick: u32,
    pub animated_tick: u32,

    pub view: Option<Box<View>>,
    /// The room this view showed when it last gave up its turn.
    pub current_room: u8,

    // Input (queued from the network)
    pub pending_left: bool,
    pub pending_right: bool,
    pub pending_keys: Vec<u8>,

    // A cutscene is playing in this view
    pub in_cutscene: bool,
    pub cutscene_script: i32,
    pub cutscene_idle: i32,

    // Something said by a character in the room, heard from another view
    pub heard_talk: bool,
    pub heard_actor: u8,
    pub heard_body: Option<usize>, // home of the speaker's figure, or the actor number of somebody else
    pub heard_buffer: Vec<u8>,
    pub heard_string: StringTab,

    // Several players per kid: which of the players of this kid this is,
    // what the others see them called, and which player stands behind each
    // kid's actor number in this player's view.
    pub number: i32,
    pub name: Vec<u8>,
    pub cast: [i32; 8],
    pub died_as: i32,

    // Testing aid: run the game's death script for this kid
    pub debug_death: bool,
    pub debug_script: i32,

    // Edna mode: the kid Edna is on her way to catch, and the one under
    // the mouse while Capture is chosen
    pub capture_target: i32,
    pub capture_hover: i32,
    /// The game moved this player's character during their own turn, and
    /// the view has to go after them all the same.
    pub follow_kid: bool,

    // Room the kid was in when this view last had its turn
    pub kid_room: i32,

    // Walking over to pick up the package of left-behind things
    pub want_package: bool,
    pub package_noun: bool,

    // A line the player typed for their kid to say
    pub pending_say: String,

    // What the inventory looked like when it was last drawn
    pub inventory_signature: u32,
}

impl MpContext {
    fn new() -> MpContext {
        MpContext {
            active: false,
            kid: 0,
            real_kid: 0,
            body: None,
            body_owned: false,
            walked_tick: 0xFFFF_FFFF,
            animated_tick: 0xFFFF_FFFF,
            view: None,
            current_room: 0,
            pending_left: false,
            pending_right: false,
            pending_keys: Vec::new(),
            in_cutscene: false,
            cutscene_script: 0,
            cutscene_idle: 0,
            heard_talk: false,
            heard_actor: 0,
            heard_body: None,
            heard_buffer: Vec::new(),
            heard_string: StringTab::default(),
            number: 1,
            name: Vec::new(),
            cast: [-1; 8],
            died_as: 0,
            debug_death: false,
            debug_script: 0,
            capture_target: 0,
            capture_hover: 0,
            follow_kid: false,
            kid_room: 0,
            want_package: false,
            package_noun: false,
            pending_say: String::new(),
            inventory_signature: 0,
        }
    }
}

pub struct Mp {
    pub ctx: Vec<MpContext>,
    /// The view whose screen pixels the engine is still holding.
    pub live_screens_of: Option<usize>,
    lobby_frame_mask: Vec<u32>,

    // Several players per kid
    pub dupes: bool,
    /// One player may be Nurse Edna.
    pub edna_mode: bool,
    /// Whose home each kid's actor number holds right now.
    slot_home: [usize; 8],
    spare_made: [bool; 8],
    cast: [i32; 8],
    holder: Vec<u8>, // player + 1 carrying each object
    moved: Vec<Moved>,
    moved_cast: [i32; 8],
    hide_active: bool,

    ending_time: i32,
    audio_room: i32, // room the sound now playing was started in; 0 = everywhere
    audio_frac: i32,
    sound_room: [u8; 256], // where each sound was asked for
    audio_quiet: i32,
    // The game's own package (the one the mailman brings), as pixels;
    // 0xFF marks see-through.
    package_sprite: Vec<u8>,
    /// Edna's face for the selection screen (0xFF: see-through), and its size.
    edna_face: Vec<u8>,
    edna_face_w: i32,
    edna_face_h: i32,
    package_w: i32,
    package_h: i32,
    chain_parent: i32,
    owner: [i8; 80],
    /// The room whose entry script set a script going (0: none). Such a
    /// script is part of the room and goes on while anybody is in it.
    script_room: [u8; 80],
    pub cur: i32,
    host: i32,
    /// Player whose cutscene everybody is currently watching, if any.
    director: i32,
    pub booting: bool,
    first_pass: bool,
    room_first_pass: bool,
    room_done: [bool; 256],
    /// For the map: rooms some player's kid has been in, and the room each
    /// player's kid was in when the map was last sent (-1: no kid).
    visited: [bool; 256],
    map_rooms: [i32; K_MP_MAX_PLAYERS],
    /// Rooms whose picture has been sent for the map.
    pictured: [bool; 256],
    reset_requested: bool,
    // Testing aid: run a tick only when told to, so that a run can be repeated exactly.
    step: bool,
    step_budget: i32,
    debug: bool,
    actor_moved: [bool; 256],
    last_palette: [u8; 768],
    palette_sent: bool,
    in_buf: Vec<u8>,
    frame_counter: u32,
    out: Option<std::fs::File>,
    input: Option<std::sync::mpsc::Receiver<Option<Vec<u8>>>>,
}

impl Mp {
    pub fn new() -> Mp {
        Mp {
            ctx: (0..NUM_CTX).map(|_| MpContext::new()).collect(),
            live_screens_of: None,
            lobby_frame_mask: Vec::new(),
            dupes: std::env::var_os("MANSION_MP_DUPES").is_some(),
            edna_mode: std::env::var_os("MANSION_MP_EDNA").is_some(),
            slot_home: [0; 8],
            spare_made: [false; 8],
            cast: [-1; 8],
            holder: vec![0; MAX_HELD_OBJECTS],
            moved: Vec::new(),
            moved_cast: [-1; 8],
            hide_active: false,
            ending_time: 0,
            audio_room: 0,
            audio_frac: 0,
            sound_room: [0; 256],
            audio_quiet: 0,
            package_sprite: Vec::new(),
            edna_face: Vec::new(),
            edna_face_w: 0,
            edna_face_h: 0,
            package_w: 0,
            package_h: 0,
            chain_parent: -1,
            owner: [SHARED as i8; 80],
            script_room: [0; 80],
            cur: SHARED,
            host: SHARED,
            director: SHARED,
            booting: true,
            first_pass: true,
            room_first_pass: true,
            room_done: [false; 256],
            visited: [false; 256],
            map_rooms: [-1; K_MP_MAX_PLAYERS],
            pictured: [false; 256],
            reset_requested: false,
            step: false,
            step_budget: 0,
            debug: std::env::var_os("MANSION_MP_DEBUG").is_some(),
            actor_moved: [false; 256],
            last_palette: [0; 768],
            palette_sent: false,
            in_buf: Vec::new(),
            frame_counter: 0,
            out: None,
            input: None,
        }
    }
}

fn is_player(p: i32) -> bool {
    p >= 0 && (p as usize) < K_MP_MAX_PLAYERS
}

impl Scumm {
    /// Set up the host: called once the engine exists, before `mp_boot`.
    pub fn mp_init(&mut self) {
        // Room transitions block the whole engine while they animate.
        self.switch_room_effect = 0;
        self.switch_room_effect2 = 0;

        if let Some(seed) = std::env::var("MANSION_MP_SEED").ok().and_then(|s| s.parse::<u32>().ok()) {
            self.rnd_set_seed(seed);
        }
        self.mp.step = std::env::var_os("MANSION_MP_STEP").is_some() && self.mp.debug;

        // Frames and events go to file descriptor 3; stdout carries log noise.
        self.mp.out = Some(open_fd3());

        // Commands are read by a thread of their own, so that a tick never
        // waits for them.
        let (tx, rx) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
        std::thread::spawn(move || {
            use std::io::Read;
            let mut stdin = std::io::stdin();
            let mut buf = [0u8; 4096];
            loop {
                match stdin.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        let _ = tx.send(None);
                        return;
                    }
                    Ok(n) => {
                        if tx.send(Some(buf[..n].to_vec())).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        self.mp.input = Some(rx);
    }

    fn mp_num_players(&self) -> i32 {
        self.mp.ctx[..K_MP_MAX_PLAYERS].iter().filter(|c| c.active).count() as i32
    }

    fn mp_pick_host(&mut self) {
        if self.mp.host != SHARED && self.mp.ctx[self.mp.host as usize].active {
            return;
        }
        self.mp.host = SHARED;
        for i in 0..K_MP_MAX_PLAYERS {
            if self.mp.ctx[i].active {
                self.mp.host = i as i32;
                break;
            }
        }
    }

    // --- Engine hooks -----------------------------------------------------

    /// A script slot was just set up (before it runs for the first time).
    pub fn mp_on_script_start(&mut self, slot: i32, where_: u8, parent_slot: i32) {
        let mut parent_slot = parent_slot;
        if self.mp.chain_parent >= 0 {
            parent_slot = self.mp.chain_parent;
            self.mp.chain_parent = -1;
        }
        let slot = slot as usize;
        let cur = self.mp.cur as i8;
        self.mp.script_room[slot] = if where_ as i32 == WIO_ROOM && self.vm.slot[slot].number as i32 == K_SCRIPT_NUM_ENCD as i32 {
            self.current_room
        } else if parent_slot != 0xFF && parent_slot >= 0 && parent_slot != slot as i32 {
            self.mp.script_room[parent_slot as usize]
        } else {
            0
        };
        if self.mp.cur == SHARED {
            self.mp.owner[slot] = SHARED as i8;
        } else if where_ != WIO_GLOBAL {
            self.mp.owner[slot] = cur;
        } else if is_interface_script(self.vm.slot[slot].number as i32) {
            self.mp.owner[slot] = cur;
        } else if parent_slot != 0xFF && parent_slot != slot as i32 {
            self.mp.owner[slot] = self.mp.owner[parent_slot as usize];
        } else {
            self.mp.owner[slot] = cur;
        }
    }

    /// The next script started replaces (chains from) the given slot.
    pub fn mp_set_chain_parent(&mut self, slot: i32) {
        self.mp.chain_parent = slot;
    }

    /// A cutscene was started by the current script; bind it to the current player.
    pub fn mp_on_cutscene(&mut self, slot: i32) {
        if slot != 0xFF && self.mp.owner[slot as usize] == SHARED as i8 {
            self.mp.owner[slot as usize] = self.mp.cur as i8;
        }
        if is_player(self.mp.cur) {
            let script = if slot != 0xFF && self.vm.slot[slot as usize].where_ == WIO_GLOBAL {
                self.vm.slot[slot as usize].number as i32
            } else {
                0
            };
            let c = &mut self.mp.ctx[self.mp.cur as usize];
            c.in_cutscene = true;
            c.cutscene_script = script;
            c.cutscene_idle = 0;
        }
    }

    /// The current cutscene ended.
    pub fn mp_on_end_cutscene(&mut self) {
        if is_player(self.mp.cur) {
            self.mp.ctx[self.mp.cur as usize].in_cutscene = false;
        }
    }

    /// Let the other players in the room see what a character says. The line
    /// is handed to their views, which show it on their own next turn.
    pub fn mp_on_actor_talk(&mut self) {
        if !is_player(self.mp.cur) || self.actor_to_print_str_for == 0xFF {
            return;
        }
        let speaker = self.actor_to_print_str_for as usize;
        if self.current_room == 0 || !self.a_is_in_current_room(speaker) {
            return;
        }
        let body = self.mp_identity_of(speaker);
        for p in 0..K_MP_MAX_PLAYERS {
            if p as i32 == self.mp.cur || !self.mp.ctx[p].active {
                continue;
            }
            if self.mp.ctx[p].current_room != self.current_room {
                continue;
            }
            let c = &mut self.mp.ctx[p];
            c.heard_talk = true;
            c.heard_actor = self.actor_to_print_str_for;
            c.heard_body = Some(body);
            c.heard_buffer = self.charset_buffer.to_vec();
            c.heard_string = self.string[0].clone();
        }
    }

    /// Who an actor number stands for right now: the home of the figure
    /// behind a kid's number, or the number itself for everybody else.
    fn mp_identity_of(&self, actor: usize) -> usize {
        if actor >= FIRST_KID as usize && actor <= LAST_KID as usize && self.mp.slot_home[actor] != 0 {
            self.mp.slot_home[actor]
        } else {
            actor
        }
    }

    /// The reverse: where that figure is in `actors` right now.
    fn mp_where_is(&self, identity: usize) -> usize {
        for n in FIRST_KID as usize..=LAST_KID as usize {
            if self.mp.slot_home[n] == identity {
                return n;
            }
        }
        identity
    }

    /// A kid can be moved to another room by something that did not happen
    /// in its player's own view: a cutscene another player watched "for"
    /// them (being thrown into the dungeon, say), or a world script. The
    /// single player game handles this when the player switches to that kid;
    /// here the player's view simply goes where their kid went.
    fn mp_follow_kid(&mut self, p: usize) {
        if self.mp.ctx[p].in_cutscene {
            return;
        }
        let kid = self.mp.ctx[p].kid;
        let room = self.actors[kid as usize].room as i32;
        // Only when somebody else moved the kid. The game itself sometimes
        // shows a room the kid is not in (the keypad close-up, for one).
        let forced = std::mem::take(&mut self.mp.ctx[p].follow_kid);
        if room == self.mp.ctx[p].kid_room && !forced {
            return;
        }
        self.mp.ctx[p].kid_room = room;
        if room == 0 || room == self.current_room as i32 {
            return;
        }

        self.current_script = 0xFF;
        self.scumm_vars[self.var_ego as usize] = kid;
        self.stop_talk();
        self.camera.follows = 0;
        self.actor_follow_camera(kid);
        self.full_redraw = true;
    }

    /// The current player clicked the "Talk" verb.
    pub fn mp_on_talk_verb(&mut self) {
        if is_player(self.mp.cur) {
            let json = format!("{{\"ev\":\"talk\",\"player\":{}}}", self.mp.cur);
            self.mp_emit_event(&json);
        }
    }

    pub fn mp_is_talk_verb(&self, verbid: i32) -> bool {
        !self.mp.booting && verbid == 7
    }

    /// Have the player's kid say a line they typed. It goes through the
    /// game's own speech, so the others in the room see it too.
    fn mp_say_typed(&mut self, p: usize) {
        let text: Vec<u8> = std::mem::take(&mut self.mp.ctx[p].pending_say).into_bytes();

        let ego = self.scumm_vars[self.var_ego as usize];
        if self.user_put <= 0 || self.current_room == 0 || !self.a_is_in_current_room(ego as usize) {
            return;
        }

        // Word-wrap, using the engine's embedded codes: 1 = new row, 3 = new page.
        let mut buffer: Vec<u8> = Vec::new();
        let (mut col, mut row) = (0usize, 0usize);
        let mut pos = 0usize;
        while pos < text.len() && buffer.len() < 512 - 48 {
            let mut end = pos;
            while end < text.len() && text[end] != b' ' {
                end += 1;
            }
            let word_len = (end - pos).min(40);
            if col != 0 && col + 1 + word_len > 40 {
                buffer.push(0xFF);
                buffer.push(if row != 0 { 3 } else { 1 });
                row ^= 1;
                col = 0;
            } else if col != 0 {
                buffer.push(b' ');
                col += 1;
            }
            buffer.extend_from_slice(&text[pos..pos + word_len]);
            col += word_len;
            pos += word_len;
            while pos < text.len() && text[pos] == b' ' {
                pos += 1;
            }
        }
        if buffer.is_empty() {
            return;
        }
        buffer.push(0);

        self.actor_to_print_str_for = ego as u8;
        self.string[0].xpos = 0;
        self.string[0].ypos = 0;
        self.string[0].right = (self.screen_width - 1) as i16;
        self.string[0].center = false;
        self.string[0].overhead = false;
        self.current_script = 0xFF;
        self.actor_talk(&buffer);
    }

    fn mp_hear_talk(&mut self, p: usize) {
        self.mp.ctx[p].heard_talk = false;

        // The speaker may stand behind another actor number in this view.
        let Some(identity) = self.mp.ctx[p].heard_body else { return };
        let speaker = self.mp_where_is(identity);
        if speaker == 0 || speaker >= self.num_actors as usize {
            return;
        }
        self.mp.ctx[p].heard_actor = speaker as u8;
        if !self.a_is_in_current_room(speaker) {
            return;
        }

        self.stop_talk();
        let heard = self.mp.ctx[p].heard_buffer.clone();
        let n = heard.len().min(self.charset_buffer.len());
        self.charset_buffer[..n].copy_from_slice(&heard[..n]);
        self.actor_to_print_str_for = speaker as u8;
        self.string[0] = self.mp.ctx[p].heard_string.clone();
        self.set_talking_actor(speaker as i32);
        // The speaker's own view runs the mouth animation.
        self.use_talk_anims = false;
        self.charset_color = self.actors[speaker].talk_color;
        self.charset_buf_pos = 0;
        self.talk_delay = 0;
        self.have_msg = 0xFF;
        self.scumm_vars[self.var_have_msg as usize] = 0xFF;
        self.scumm_vars[self.var_charcount as usize] = 0;
        self.have_actor_speech_msg = true;
    }

    /// Cutscenes are watched by everybody: while one plays, only the view
    /// it plays in runs, and its picture goes to all players.
    fn mp_update_director(&mut self) {
        if self.mp.director != SHARED {
            let d = &self.mp.ctx[self.mp.director as usize];
            if !d.active || !d.in_cutscene {
                self.mp.director = SHARED;
            }
        }
        if self.mp.director != SHARED {
            return;
        }
        for p in 0..K_MP_MAX_PLAYERS {
            if self.mp.ctx[p].active && self.mp.ctx[p].in_cutscene {
                self.mp.director = p as i32;
                // Nobody else acts until it is over; forget half-made input.
                for q in 0..K_MP_MAX_PLAYERS {
                    if q != p {
                        self.mp.ctx[q].pending_left = false;
                        self.mp.ctx[q].pending_right = false;
                        self.mp.ctx[q].pending_keys.clear();
                    }
                }
                return;
            }
        }
    }

    /// Whether slot i is something the code running right now may stop/see by number.
    pub fn mp_slot_visible(&self, slot: i32, script_number: i32) -> bool {
        if is_interface_script(script_number) {
            return self.mp.owner[slot as usize] as i32 == self.mp.cur;
        }
        true
    }

    /// Whether slot i belongs to the current player's room (local/object scripts).
    pub fn mp_slot_is_mine(&self, slot: i32) -> bool {
        self.mp.owner[slot as usize] as i32 == self.mp.cur
    }

    /// Whether freezing/unfreezing by the current script affects slot i.
    pub fn mp_slot_in_freeze_scope(&self, slot: i32) -> bool {
        let o = self.mp.owner[slot as usize] as i32;
        o == self.mp.cur || o == SHARED
    }

    /// Whether slot i should run during the current pass.
    pub fn mp_slot_runs_now(&self, slot: i32) -> bool {
        // World scripts run on the host's turn, or the director's while a cutscene plays.
        let world_turn = if self.mp.director != SHARED { self.mp.director } else { self.mp.host };
        let o = self.mp.owner[slot as usize] as i32;
        o == self.mp.cur || (o == SHARED && self.mp.cur == world_turn)
    }

    /// Whether some other player currently looks at the given room.
    pub fn mp_room_visible_elsewhere(&self, room: i32) -> bool {
        if room == 0 {
            return false;
        }
        for i in 0..K_MP_MAX_PLAYERS {
            if i as i32 != self.mp.cur && self.mp.ctx[i].active && self.mp.ctx[i].current_room as i32 == room {
                return true;
            }
        }
        false
    }

    /// The first other player who looks at the given room.
    fn mp_other_viewer(&self, room: i32) -> Option<usize> {
        if room == 0 {
            return None;
        }
        (0..K_MP_MAX_PLAYERS).find(|&i| i as i32 != self.mp.cur && self.mp.ctx[i].active && self.mp.ctx[i].current_room as i32 == room)
    }

    /// Whether the script running now is the entry script of a room that
    /// somebody else is already in. What it would set going is going.
    pub fn mp_entering_live_room(&self) -> bool {
        self.current_script != 0xFF
            && self.vm.slot[self.current_script as usize].where_ as i32 == WIO_ROOM
            && self.vm.slot[self.current_script as usize].number as i32 == K_SCRIPT_NUM_ENCD as i32
            && self.mp_room_visible_elsewhere(self.current_room as i32)
    }

    /// Whether the script running now is the exit script of a room that
    /// somebody else stays in. The room is not to be shut down then: its
    /// scripts and sounds go on and its creatures stay where they are.
    pub fn mp_leaving_live_room(&self) -> bool {
        self.current_script != 0xFF
            && self.vm.slot[self.current_script as usize].where_ as i32 == WIO_ROOM
            && self.vm.slot[self.current_script as usize].number as i32 == K_SCRIPT_NUM_EXCD as i32
            && self.mp_room_visible_elsewhere(self.current_room as i32)
    }

    /// The current player is about to stop looking at the current room.
    /// The room's own scripts that ran on this player's turns pass to
    /// somebody who stays; a script sees the room of whoever runs it.
    pub fn mp_hand_over_room_scripts(&mut self) {
        let room = self.current_room;
        let Some(heir) = self.mp_other_viewer(room as i32) else {
            return;
        };
        for i in 0..self.vm.slot.len() {
            let ss = &self.vm.slot[i];
            if ss.status != SS_DEAD
                && ss.where_ == WIO_GLOBAL
                && self.mp.owner[i] as i32 == self.mp.cur
                && self.mp.script_room[i] == room
                && !is_interface_script(ss.number as i32)
            {
                self.mp.owner[i] = heir as i8;
            }
        }
    }

    pub fn mp_room_first_pass(&self) -> bool {
        self.mp.room_first_pass
    }

    pub fn mp_first_pass(&self) -> bool {
        self.mp.first_pass
    }

    pub fn mp_is_booting(&self) -> bool {
        self.mp.booting
    }

    pub fn mp_request_reset(&mut self) {
        self.mp.reset_requested = true;
    }

    /// An actor was repositioned while its room was not the current one.
    pub fn mp_mark_actor_moved(&mut self, actor: i32) {
        self.mp.actor_moved[(actor & 0xFF) as usize] = true;
    }

    pub fn mp_current_player(&self) -> i32 {
        self.mp.cur
    }

    pub fn mp_dupes(&self) -> bool {
        self.mp.dupes
    }

    // --- Context switching ------------------------------------------------

    fn mp_swap_out(&mut self, ci: usize) {
        self.mp.ctx[ci].current_room = self.current_room;
        self.view_settle_screens();
        let view = self.view_save();
        self.mp.ctx[ci].view = Some(view);
        self.mp.live_screens_of = Some(ci);

        // The live engine now has no view at all.
        self.current_room = 0;
        self.room_resource = 0;
        self.view_clear_flashlight();

        self.mp_install_bodies(SHARED);
    }

    fn mp_swap_in(&mut self, ci: usize) {
        self.mp_install_bodies(if ci < K_MP_MAX_PLAYERS { ci as i32 } else { SHARED });

        self.view_settle_screens();
        if let Some(view) = self.mp.ctx[ci].view.take() {
            self.view_restore(view);
        }

        self.view_clear_flashlight();
        self.current_script = 0xFF;

        if self.room_resource != 0 {
            self.ensure_resource_loaded(RT_ROOM, self.room_resource as i32);
        }

        // Actors may have entered this room while another view was active.
        if self.current_room != 0 {
            for i in 1..self.num_actors as usize {
                if !self.a_is_in_current_room(i) {
                    continue;
                }
                if !self.actors[i].visible && self.actors[i].costume != 0 {
                    self.a_show_actor(i);
                } else if self.mp.actor_moved[i] {
                    self.a_adjust_actor_pos(i);
                    self.actors[i].need_redraw = true;
                }
                self.mp.actor_moved[i] = false;
            }
        }
    }

    /// Make the live engine state a brand new, empty view (no room loaded)
    /// and give it its own screen buffers. The context itself is filled in
    /// when it is swapped out for the first time.
    fn mp_init_fresh(&mut self, ci: usize) {
        self.mp.ctx[CTX_BLANK].view = self.mp.ctx[CTX_TEMPLATE].view.clone();
        self.mp_swap_in(CTX_BLANK);

        // No verbs yet; the game's verb script builds them for this view.
        for i in 1..self.num_verbs {
            self.res_nuke_resource(RT_VERB, i);
            self.verbs[i as usize].verbid = 0;
            self.verbs[i as usize].curmode = 0;
            self.verbs[i as usize].saveid = 0;
        }

        self.view_fresh_screens();
        self.charset.has_mask = false;

        let c = &mut self.mp.ctx[ci];
        c.pending_left = false;
        c.pending_right = false;
        c.pending_keys.clear();
        c.in_cutscene = false;
        c.heard_talk = false;
        c.pending_say.clear();
        c.want_package = false;
        c.package_noun = false;
        c.inventory_signature = 0;
    }

    // --- Boot -------------------------------------------------------------

    /// Run the boot script unattended until the world is ready for players.
    pub fn mp_boot(&mut self) {
        let mut arrived = false;
        let mut done = false;

        // Play through the kid selection screen and the arrival scene
        // without anybody watching.
        let mut iter = 0;
        while iter < 100000 && !done {
            iter += 1;
            let mut delta = self.scumm_vars[self.var_timer_next as usize];
            if delta < 1 {
                delta = 1;
            }
            self.scumm_loop(delta);

            let override_armed = self.vm.cut_scene_ptr[0] != 0;
            if self.is_script_running(SCRIPT_BOOT) {
                if self.current_room as i32 == ROOM_SELECT && override_armed {
                    // Pretend three kids were chosen and the intro was skipped.
                    self.scumm_vars[110] = 0;
                    self.scumm_vars[111] = 3;
                    self.scumm_vars[48] = 1;
                    self.scumm_vars[49] = 2;
                    self.abort_cutscene();
                }
            } else if self.is_script_running(SCRIPT_ARRIVE) {
                arrived = true;
                if override_armed {
                    self.abort_cutscene();
                }
            } else if arrived {
                done = true;
            }
        }
        if !done {
            panic!("Multiplayer boot did not complete");
        }

        // Nobody is playing yet: take all kids out of the world.
        for kid in FIRST_KID..=LAST_KID {
            self.a_stop_actor_moving(kid as usize);
            self.a_put_actor(kid as usize, 0, 0, 0);
        }
        self.stop_talk();
        self.camera.follows = 0;
        self.start_scene(0, None, 0);

        for i in 0..self.vm.slot.len() {
            // Interface scripts left over from booting belong to nobody.
            let ss = &mut self.vm.slot[i];
            if ss.status != SS_DEAD && ss.where_ == WIO_GLOBAL && is_interface_script(ss.number as i32) {
                ss.status = SS_DEAD;
            }
        }

        self.mp_swap_out(CTX_TEMPLATE);
        self.view_free(CTX_TEMPLATE);
        self.mp.booting = false;

        // From here on the kids' actor numbers hold whichever figure the
        // view of the moment needs; the game's own seven have homes.
        while self.actors.len() < NUM_ACTOR_ENTRIES {
            let n = self.actors.len() as i32;
            self.actors.push(Actor::new(n));
        }
        for kid in FIRST_KID as usize..=LAST_KID as usize {
            self.mp.slot_home[kid] = HOME_ORIG + kid;
        }

        self.mp_setup_lobby();
    }

    // --- Lobby ------------------------------------------------------------

    /// The lobby is a view of the game's kid selection room that belongs to
    /// no player. It is drawn whenever the set of kids in play changes.
    fn mp_setup_lobby(&mut self) {
        self.mp_init_fresh(CTX_LOBBY);
        self.mp.cur = LOBBY_PLAYER;
        self.current_script = 0xFF;
        self.mp_learn_package_sprite();
        self.start_scene(ROOM_SELECT, None, 0);
        self.mp_kill_lobby_scripts();

        // Tell the server where the portraits are on screen.
        let mut json = String::from("{\"ev\":\"ready\",\"portraits\":[");
        let top = self.virtscr[0].topline as i32;
        let mut first = true;
        for &(kid, object) in LOBBY_PORTRAITS.iter() {
            let idx = self.get_object_index(object);
            if idx < 0 {
                continue;
            }
            let od = &self.objs[idx as usize];
            json += &format!(
                "{}{{\"kid\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
                if first { "" } else { "," },
                kid,
                od.x_pos,
                od.y_pos as i32 + top,
                od.width,
                od.height
            );
            first = false;
        }
        if self.mp.edna_mode {
            self.mp_learn_edna_face();
            if let Some((x, y, w, h)) = self.mp_edna_face_rect() {
                // The same margins as a kid's portrait has around the face.
                json += &format!(",{{\"kid\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", ACTOR_EDNA, x - 4, y - 6, w + 8, h + 12);
            }
        }
        json += "]}";

        self.mp_learn_lobby_frame();

        self.mp_swap_out(CTX_LOBBY);
        self.mp.cur = SHARED;

        self.mp_render_lobby();
        self.mp_emit_event(&json);
    }

    fn mp_kill_lobby_scripts(&mut self) {
        for i in 0..self.vm.slot.len() {
            if self.mp.owner[i] as i32 == LOBBY_PLAYER {
                self.vm.slot[i].status = SS_DEAD;
                self.mp.owner[i] = SHARED as i8;
            }
        }
    }

    fn mp_draw_lobby_scene(&mut self) {
        self.mp.room_first_pass = true;
        self.update_object_states();
        self.full_redraw = true;
        self.scumm_loop_handle_drawing();
        self.scumm_loop_handle_actors();
        self.full_redraw = false;
        self.do_effect = false;
    }

    /// Offset of a pixel of the main virtual screen, as `VirtScreen::getPixels`.
    fn mp_main_px(&self, x: i32, y: i32) -> usize {
        let vs = &self.virtscr[0];
        (y * vs.pitch as i32 + vs.xstart as i32 + x) as usize
    }

    /// Learn what a selection frame looks like by drawing another portrait
    /// with and without one: a list of (dx, dy, frame colour, plain colour)
    /// entries relative to the portrait's object.
    fn mp_learn_lobby_frame(&mut self) {
        let obj = LOBBY_PORTRAITS[1].1;
        let idx = self.get_object_index(obj);
        if idx < 0 {
            return;
        }
        let (ox, oy, ow, oh) = {
            let od = &self.objs[idx as usize];
            (od.x_pos as i32, od.y_pos as i32, od.width as i32, od.height as i32)
        };
        if ow > 255 || oh > 255 {
            return;
        }

        let mut plain: Vec<u8> = Vec::new();
        let st = self.get_state(obj);
        self.put_state(obj, st & !K_OBJECT_STATE_INTRINSIC);
        self.mp_draw_lobby_scene();
        for y in 0..oh {
            for x in 0..ow {
                plain.push(self.virtscr[0].pixels[self.mp_main_px(ox + x, oy + y)]);
            }
        }

        let st = self.get_state(obj);
        self.put_state(obj, st | K_OBJECT_STATE_INTRINSIC);
        self.mp_draw_lobby_scene();
        for y in 0..oh {
            for x in 0..ow {
                let framed = self.virtscr[0].pixels[self.mp_main_px(ox + x, oy + y)];
                let off = plain[(y * ow + x) as usize];
                if framed != off {
                    self.mp.lobby_frame_mask.push(x as u32 | (y as u32) << 8 | (framed as u32) << 16 | (off as u32) << 24);
                }
            }
        }
        let st = self.get_state(obj);
        self.put_state(obj, st & !K_OBJECT_STATE_INTRINSIC);
    }

    /// Edna has no portrait like the kids. Draw her as the game does,
    /// standing and facing us, in the selection room with and without her:
    /// what differs is Edna. Her head is her face on that screen.
    fn mp_learn_edna_face(&mut self) {
        let a = ACTOR_EDNA as usize;
        let saved = self.actors[a].clone();
        self.mp_draw_lobby_scene();
        let plain = self.virtscr[0].pixels.clone();

        let room = self.current_room as i32;
        self.actors[a].room = room as u8;
        self.actors[a].facing = 180;
        self.a_put_actor(a, 20, 60, room);
        self.a_show_actor(a);
        self.mp_draw_lobby_scene();
        let drawn = self.virtscr[0].pixels.clone();
        self.a_hide_actor(a);
        self.actors[a] = saved;
        self.mp_draw_lobby_scene();

        let (w, h, pitch, xs) = {
            let vs = &self.virtscr[0];
            (vs.w as i32, vs.h as i32, vs.pitch as i32, vs.xstart as i32)
        };
        let at = |x: i32, y: i32| (y * pitch + xs + x) as usize;
        let (mut x0, mut x1, mut y0) = (w, -1, -1);
        for y in 0..h {
            for x in 0..w {
                if drawn.get(at(x, y)) != plain.get(at(x, y)) {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    if y0 < 0 {
                        y0 = y;
                    }
                }
            }
        }
        if x1 < 0 {
            return;
        }
        let fh = EDNA_FACE_ROWS.min(h - y0);
        let fw = x1 - x0 + 1;
        let mut face = vec![0xFFu8; (fw * fh) as usize];
        for y in 0..fh {
            for x in 0..fw {
                let i = at(x0 + x, y0 + y);
                if drawn.get(i) != plain.get(i) {
                    face[(y * fw + x) as usize] = drawn[i];
                }
            }
        }
        self.mp.edna_face = face;
        self.mp.edna_face_w = fw;
        self.mp.edna_face_h = fh;
    }

    /// Where Edna's face is on the selection screen.
    fn mp_edna_face_rect(&self) -> Option<(i32, i32, i32, i32)> {
        if self.mp.edna_face.is_empty() {
            return None;
        }
        let (w, h) = (self.mp.edna_face_w * EDNA_FACE_SCALE, self.mp.edna_face_h * EDNA_FACE_SCALE);
        Some((160 - w / 2, EDNA_FACE_TOP, w, h))
    }

    /// Put Edna's face below the kids, framed like a kid in play while
    /// somebody is her.
    fn mp_draw_edna_face(&mut self) {
        let Some((fx, fy, w, h)) = self.mp_edna_face_rect() else { return };
        let fw = self.mp.edna_face_w;
        for y in 0..h {
            for x in 0..w {
                let c = self.mp.edna_face[((y / EDNA_FACE_SCALE) * fw + x / EDNA_FACE_SCALE) as usize];
                let (sx, sy) = (fx + x, fy + y);
                if c != 0xFF && (0..320).contains(&sx) && (0..200).contains(&sy) {
                    self.screen[(sy * 320 + sx) as usize] = c;
                }
            }
        }
        if self.mp_edna_player().is_some() {
            // The colour of the game's own selection frame.
            let color = self.mp.lobby_frame_mask.first().map(|m| ((m >> 16) & 0xFF) as u8).unwrap_or(15);
            let (l, t, r, b) = (fx - 3, fy - 3, fx + w + 2, (fy + h + 2).min(199));
            for x in l..=r {
                for yy in [t, b] {
                    if (0..320).contains(&x) {
                        self.screen[(yy * 320 + x) as usize] = color;
                    }
                }
            }
            for y in t..=b {
                for xx in [l, r] {
                    if (0..320).contains(&xx) {
                        self.screen[(y * 320 + xx) as usize] = color;
                    }
                }
            }
        }
    }

    /// Borrow the look of the game's own package: visit the room it is
    /// delivered to and draw that room with and without it. What differs is
    /// the package.
    fn mp_learn_package_sprite(&mut self) {
        self.start_scene(ROOM_PACKAGE, None, 0);
        self.mp_kill_lobby_scripts();

        let idx = self.get_object_index(OBJ_PACKAGE);
        if idx < 0 {
            return;
        }
        let (ox, oy, ow, oh) = {
            let od = &self.objs[idx as usize];
            (od.x_pos as i32, od.y_pos as i32, od.width as i32, od.height as i32)
        };
        self.set_camera_at(if ox < 160 { 160 } else { ox }, 0);
        let old_state = self.get_state(OBJ_PACKAGE);

        // The package is part of the room's picture; the object paints grass
        // over it for as long as its state bit is set.
        self.put_state(OBJ_PACKAGE, old_state | K_OBJECT_STATE_INTRINSIC);
        self.mp_draw_lobby_scene();
        let left = ox - self.virtscr[0].xstart as i32;
        if left < 0 || left + ow > self.virtscr[0].w as i32 || oy + oh > self.virtscr[0].h as i32 || ow > 64 || oh > 64 {
            self.put_state(OBJ_PACKAGE, old_state);
            return;
        }
        let mut plain: Vec<u8> = Vec::new();
        for y in 0..oh {
            for x in 0..ow {
                plain.push(self.virtscr[0].pixels[self.mp_main_px(left + x, oy + y)]);
            }
        }

        self.put_state(OBJ_PACKAGE, old_state & !K_OBJECT_STATE_INTRINSIC);
        self.mp_draw_lobby_scene();
        let mut sprite: Vec<u8> = Vec::new();
        let (mut x0, mut x1, mut y0, mut y1) = (ow, -1, oh, -1);
        for y in 0..oh {
            // Everything between the first and the last changed pixel of a
            // row is package, even where it happens to match the floor.
            let (mut first, mut last) = (-1, -1);
            for x in 0..ow {
                let px = self.virtscr[0].pixels[self.mp_main_px(left + x, oy + y)];
                sprite.push(px);
                if px != plain[(y * ow + x) as usize] {
                    if first < 0 {
                        first = x;
                    }
                    last = x;
                }
            }
            for x in 0..ow {
                if x < first || x > last {
                    sprite[(y * ow + x) as usize] = 0xFF;
                }
            }
            if first >= 0 {
                x0 = x0.min(first);
                x1 = x1.max(last);
                y0 = y0.min(y);
                y1 = y;
            }
        }
        self.put_state(OBJ_PACKAGE, old_state);
        if x1 < 0 {
            return;
        }

        self.mp.package_w = x1 - x0 + 1;
        self.mp.package_h = y1 - y0 + 1;
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.mp.package_sprite.push(sprite[(y * ow + x) as usize]);
            }
        }
    }

    fn mp_render_lobby(&mut self) {
        self.mp_swap_in(CTX_LOBBY);
        self.mp.cur = LOBBY_PLAYER;

        // The game marks a chosen kid's portrait; here that means "in play".
        for &(kid, obj) in LOBBY_PORTRAITS.iter() {
            let taken = self.mp.ctx[..K_MP_MAX_PLAYERS].iter().any(|c| c.active && c.real_kid == kid);
            let st = self.get_state(obj);
            if taken {
                self.put_state(obj, st | K_OBJECT_STATE_INTRINSIC);
            } else {
                self.put_state(obj, st & !K_OBJECT_STATE_INTRINSIC);
            }
        }

        self.mp_draw_lobby_scene();

        // The first kid's selection frame is part of the room picture, since
        // the original game always has him in the party. Take it off while
        // nobody plays him.
        let first_taken = self.mp.ctx[..K_MP_MAX_PLAYERS].iter().any(|c| c.active && c.real_kid == LOBBY_PORTRAITS[0].0);
        if !first_taken && !self.mp.lobby_frame_mask.is_empty() {
            let idx = self.get_object_index(LOBBY_PORTRAITS[0].1);
            if idx >= 0 {
                let (ox, oy) = (self.objs[idx as usize].x_pos as i32, self.objs[idx as usize].y_pos as i32);
                for i in 0..self.mp.lobby_frame_mask.len() {
                    let m = self.mp.lobby_frame_mask[i];
                    let (dx, dy) = ((m & 0xFF) as i32, ((m >> 8) & 0xFF) as i32);
                    let off = self.mp_main_px(ox + dx, oy + dy);
                    if self.virtscr[0].pixels[off] as u32 == (m >> 16) & 0xFF {
                        self.virtscr[0].pixels[off] = ((m >> 24) & 0xFF) as u8;
                    }
                }
            }
        }

        self.mp_push_view_to_screen();
        self.mp_draw_edna_face();
        self.mp_emit_frame(LOBBY_FRAME, false);

        self.mp_swap_out(CTX_LOBBY);
        self.mp.cur = SHARED;
    }

    /// All views share one output screen; push the current one to it in full.
    fn mp_push_view_to_screen(&mut self) {
        self.update_palette();
        self.mp_push_strips();
    }

    fn mp_push_strips(&mut self) {
        for i in 0..3 {
            let h = self.virtscr[i].h as i32;
            self.virtscr[i].set_dirty_range(0, h);
        }
        self.camera.last.x = self.camera.cur.x - 1;
        self.draw_dirty_screen_parts();
        self.camera.last = self.camera.cur;
    }

    // --- Players ----------------------------------------------------------

    fn mp_join(&mut self, player: i32, kid: i32) {
        let edna = kid == ACTOR_EDNA && self.mp.edna_mode;
        if !is_player(player) || (!edna && (kid < FIRST_KID || kid > LAST_KID)) {
            return;
        }
        let p = player as usize;
        if self.mp.ctx[p].active {
            return;
        }
        let unavailable = self.mp.ctx[..K_MP_MAX_PLAYERS].iter().any(|c| c.active && c.real_kid == kid);
        if unavailable && (!self.mp.dupes || edna) {
            let json = format!("{{\"ev\":\"rejected\",\"player\":{},\"kid\":{}}}", player, kid);
            self.mp_emit_event(&json);
            return;
        }

        self.mp_init_fresh(p);
        {
            let c = &mut self.mp.ctx[p];
            c.active = true;
            c.kid = kid;
            c.real_kid = kid;
            c.walked_tick = 0xFFFF_FFFF;
            c.animated_tick = 0xFFFF_FFFF;
            c.died_as = 0;
            c.cast = [-1; 8];
            // "Bernard", then "Bernard 2", "Bernard 3"...
            c.number = 1;
        }
        loop {
            let n = self.mp.ctx[p].number;
            let taken = (0..K_MP_MAX_PLAYERS).any(|i| i != p && self.mp.ctx[i].active && self.mp.ctx[i].real_kid == kid && self.mp.ctx[i].number == n);
            if !taken {
                break;
            }
            self.mp.ctx[p].number += 1;
        }
        {
            let mut name: Vec<u8> = Vec::new();
            if let Some(base) = self.get_resource_address(RT_ACTOR_NAME, kid) {
                for &b in base.iter() {
                    if b == 0 || b == b'@' || name.len() >= 40 - 8 {
                        break;
                    }
                    name.push(b);
                }
            }
            if self.mp.ctx[p].number > 1 {
                name.extend_from_slice(format!(" {}", self.mp.ctx[p].number).as_bytes());
            }
            self.mp.ctx[p].name = name;
        }
        self.mp.cur = player;

        // The first player of a kid gets the game's own actor; anybody after
        // that gets a figure of their own that looks the same. Edna is just
        // the game's Edna.
        if edna {
            self.mp.ctx[p].body = None;
            self.mp.ctx[p].body_owned = false;
        } else if unavailable {
            let home = HOME_OWN + p;
            let orig = self.mp_where_is(HOME_ORIG + kid as usize);
            self.actors[home] = Actor::new(kid);
            self.a_init_actor(home, -1);
            self.a_set_actor_costume(home, kid);
            self.actors[home].palette = self.actors[orig].palette.clone();
            self.actors[home].sound = self.actors[orig].sound.clone();
            self.actors[home].talk_color = self.actors[orig].talk_color;
            self.mp.ctx[p].body = Some(home);
            self.mp.ctx[p].body_owned = true;
        } else {
            self.mp.ctx[p].body = Some(HOME_ORIG + kid as usize);
            self.mp.ctx[p].body_owned = false;
        }
        self.mp_install_bodies(player);
        for i in 0..MAX_HELD_OBJECTS {
            if self.mp.holder[i] as i32 == player + 1 {
                self.mp.holder[i] = 0;
            }
        }
        self.mp_hide_others_things(player);

        // Arrive in front of the mansion; Edna by the fridge in the kitchen,
        // where the game first puts her.
        let a = kid as usize;
        if !edna && self.actors[a].costume == 0 {
            self.mp_revive_kid(kid);
        }
        self.scumm_vars[self.var_ego as usize] = kid;
        self.a_stop_actor_moving(a);
        if edna {
            self.mp_edna_takes_over();
            self.actors[a].room = ROOM_KITCHEN as u8;
            self.a_put_actor(a, 62, 56, ROOM_KITCHEN);
        } else {
            // (V2 actor positions are kept in script units, not pixels.)
            let x = 20 + kid * 2 + if unavailable { (player % 5) - 2 } else { 0 };
            let y = 58 + ((kid + if unavailable { player } else { 0 }) & 1) * 2;
            self.a_put_actor(a, x, y, ROOM_OUTSIDE);
        }
        self.current_script = 0xFF;
        self.actor_follow_camera(kid);
        self.run_script(SCRIPT_VERBS, false, false, None, 0);
        if edna {
            self.mp_edna_verbs();
        }
        self.redraw_verbs();
        self.mp.ctx[p].kid_room = self.actors[a].room as i32;
        self.mp.ctx[p].capture_target = 0;

        self.mp_show_others_things(player);
        self.mp_swap_out(p);
        self.mp.cur = SHARED;
        self.mp_pick_host();
        self.mp_render_lobby();

        let json = format!("{{\"ev\":\"joined\",\"player\":{},\"kid\":{},\"n\":{}}}", player, kid, self.mp.ctx[p].number);
        self.mp_emit_event(&json);
    }

    /// When a kid dies the game takes its costume away and leaves a
    /// tombstone. Its player goes back to the lobby and the kid is out of
    /// this world.
    fn mp_check_deaths(&mut self) {
        for p in 0..K_MP_MAX_PLAYERS {
            if !self.mp.ctx[p].active || self.mp.ctx[p].in_cutscene {
                continue;
            }
            let a = self.mp_actor_of(p);
            if self.actors[a].costume != 0 {
                continue;
            }
            let kid = self.mp.ctx[p].real_kid;
            let actor = if self.mp.ctx[p].died_as != 0 { self.mp.ctx[p].died_as } else { self.mp.ctx[p].kid };
            // With several players per kid nobody stays dead: the kid can be
            // picked again at once, and the others playing it carry on.
            let dupes = self.mp.dupes;
            self.mp_leave(p as i32, !dupes);
            if dupes {
                self.mp_undo_death(actor, kid);
            }
            let json = format!("{{\"ev\":\"died\",\"player\":{},\"kid\":{}}}", p, kid);
            self.mp_emit_event(&json);
        }
    }

    /// Undo what the game's death script did to a kid, so that it can be
    /// played again: give back its costume, let it move, and take down a
    /// tombstone.
    fn mp_revive_kid(&mut self, kid: i32) {
        let a = kid as usize;
        self.a_put_actor(a, 0, 0, 0);
        self.a_set_actor_costume(a, kid);
        // The boot script recolours one kid's costume; a fresh costume loses that.
        if kid == 3 {
            self.a_set_palette(a, 3, 1);
        }
        self.mp_undo_death(kid, kid);
    }

    /// The game's bookkeeping for a death, taken back.
    fn mp_undo_death(&mut self, slot: i32, kid: i32) {
        // Bit variable 2952 + actor: "this kid cannot move". The game knows
        // who died by the actor number they had in the view it happened in.
        let bit = VAR_KID_FROZEN_BITS + slot;
        self.scumm_vars[(bit >> 4) as usize] &= !(1 << (bit & 0x0F));

        // The death count picks the tombstone (objects 62..64) and ends the
        // game at three.
        if self.scumm_vars[VAR_DEATH_COUNT] > 0 {
            self.scumm_vars[VAR_DEATH_COUNT] -= 1;
            let deaths = self.scumm_vars[VAR_DEATH_COUNT];
            if deaths < 3 {
                let stone = OBJ_FIRST_TOMBSTONE + deaths;
                let st = self.get_state(stone);
                self.put_state(stone, st | K_OBJECT_STATE_INTRINSIC | K_OBJECT_STATE_UNTOUCHABLE);
            }
        }
        if slot == 3 {
            self.scumm_vars[VAR_DAVE_DEAD] = 0;
        }

        if kid >= FIRST_KID && kid <= LAST_KID {
            // Things held back for the others playing this kid go back to them.
            let back = if self.mp_instances_of(kid) > 0 { kid } else { PACKAGE_OWNER };
            for i in 0..self.num_inventory as usize {
                let obj = self.inventory[i] as i32;
                if obj != 0 && self.get_owner(obj) == HELD_OWNER {
                    self.put_owner(obj, back);
                }
            }
            // The game's own actor for this kid is whole again for whoever
            // picks the kid next.
            let orig = self.mp_where_is(HOME_ORIG + kid as usize);
            if self.actors[orig].costume == 0 {
                self.a_put_actor(orig, 0, 0, 0);
                self.a_set_actor_costume(orig, kid);
                if kid == 3 {
                    self.a_set_palette(orig, 3, 1);
                }
            }
        }
    }

    // --- Several players per kid -----------------------------------------

    fn mp_instances_of(&self, kid: i32) -> i32 {
        self.mp.ctx[..K_MP_MAX_PLAYERS].iter().filter(|c| c.active && c.real_kid == kid).count() as i32
    }

    /// The player whose figure this is (given where it is in `actors`).
    fn mp_owner_of_body(&self, actor: usize) -> Option<usize> {
        let identity = self.mp_identity_of(actor);
        (0..K_MP_MAX_PLAYERS).find(|&p| self.mp.ctx[p].active && self.mp.ctx[p].body == Some(identity))
    }

    /// The actor a player controls: their own figure, or the radiation suit.
    fn mp_actor_of(&self, p: usize) -> usize {
        let c = &self.mp.ctx[p];
        if c.kid == c.real_kid {
            if let Some(home) = c.body {
                return self.mp_where_is(home);
            }
        }
        c.kid as usize
    }

    /// Scripts know each kid by its actor number, and there are seven of
    /// those. With several players per kid, every player's view has its own
    /// cast: the player is their own kid, and the other numbers go first to
    /// whoever is in the room with them, whatever kid they picked. That
    /// makes each of them somebody to click on, talk to and hand things to.
    /// Anybody who is in the room beyond seven is still drawn, but cannot be
    /// picked out.
    fn mp_compute_cast(&mut self, player: i32) -> [i32; 8] {
        let mut cast = [-1i32; 8];
        let mut used = [false; K_MP_MAX_PLAYERS];
        let viewer = is_player(player) && self.mp.ctx[player as usize].active;
        let room = if viewer { self.mp.ctx[player as usize].current_room as i32 } else { 0 };

        let ok = |s: &Scumm, q: i32| -> bool {
            is_player(q) && {
                let c = &s.mp.ctx[q as usize];
                c.active && c.kid == c.real_kid && c.body.is_some()
            }
        };
        let here = |s: &Scumm, used: &[bool; K_MP_MAX_PLAYERS], q: i32| -> bool {
            ok(s, q) && !used[q as usize] && room != 0 && {
                let at = s.mp_where_is(s.mp.ctx[q as usize].body.unwrap());
                s.actors[at].room as i32 == room
            }
        };

        if viewer && self.mp.dupes {
            let mine = self.mp.ctx[player as usize].cast;
            if ok(self, player) {
                cast[self.mp.ctx[player as usize].kid as usize] = player;
                used[player as usize] = true;
            }
            // Whoever is here keeps the number they had last time.
            for n in FIRST_KID as usize..=LAST_KID as usize {
                let q = mine[n];
                if cast[n] < 0 && here(self, &used, q) {
                    cast[n] = q;
                    used[q as usize] = true;
                }
            }
            // Newcomers to the room: their own kid's number if it is free...
            for q in 0..K_MP_MAX_PLAYERS as i32 {
                if here(self, &used, q) && cast[self.mp.ctx[q as usize].real_kid as usize] < 0 {
                    cast[self.mp.ctx[q as usize].real_kid as usize] = q;
                    used[q as usize] = true;
                }
            }
            // ...or any number that is.
            for q in 0..K_MP_MAX_PLAYERS as i32 {
                if !here(self, &used, q) {
                    continue;
                }
                for n in FIRST_KID as usize..=LAST_KID as usize {
                    if cast[n] < 0 {
                        cast[n] = q;
                        used[q as usize] = true;
                        break;
                    }
                }
            }
            // Numbers left over stand for kids that are somewhere else.
            for n in FIRST_KID as usize..=LAST_KID as usize {
                let q = mine[n];
                if cast[n] < 0 && ok(self, q) && !used[q as usize] && self.mp.ctx[q as usize].real_kid == n as i32 {
                    cast[n] = q;
                    used[q as usize] = true;
                }
            }
        } else if viewer && ok(self, player) {
            cast[self.mp.ctx[player as usize].kid as usize] = player;
            used[player as usize] = true;
        }
        for n in FIRST_KID as usize..=LAST_KID as usize {
            let mut q = 0;
            while q < K_MP_MAX_PLAYERS as i32 && cast[n] < 0 {
                if ok(self, q) && !used[q as usize] && self.mp.ctx[q as usize].real_kid == n as i32 {
                    cast[n] = q;
                    used[q as usize] = true;
                }
                q += 1;
            }
        }
        if viewer {
            self.mp.ctx[player as usize].cast = cast;
        }
        cast
    }

    fn mp_is_cast(&self, actor: usize) -> bool {
        actor >= FIRST_KID as usize && actor <= LAST_KID as usize
    }

    /// What a figure is called, if not what its actor number says.
    pub fn mp_name_of(&self, actor: usize) -> Option<Vec<u8>> {
        if !self.mp.dupes {
            return None;
        }
        let p = self.mp_owner_of_body(actor)?;
        let c = &self.mp.ctx[p];
        if c.kid == c.real_kid {
            let mut name = c.name.clone();
            name.push(0);
            Some(name)
        } else {
            None
        }
    }

    /// Put the figures of this view's cast behind the kids' actor numbers.
    fn mp_install_bodies(&mut self, player: i32) {
        if self.mp.slot_home[FIRST_KID as usize] == 0 {
            return;
        }
        let cast = self.mp_compute_cast(player);
        self.mp.cast = cast;

        // Everybody goes home first.
        for kid in FIRST_KID as usize..=LAST_KID as usize {
            let home = self.mp.slot_home[kid];
            self.actors.swap(kid, home);
        }
        for p in 0..K_MP_MAX_PLAYERS {
            if self.mp.ctx[p].active {
                if let Some(home) = self.mp.ctx[p].body {
                    self.actors[home].number = self.mp.ctx[p].real_kid as _;
                }
            }
        }
        for kid in FIRST_KID as usize..=LAST_KID as usize {
            let mut home = if cast[kid] >= 0 { self.mp.ctx[cast[kid] as usize].body } else { None };
            if home.is_none() {
                // Nobody: the game's own actor for this kid, unless that is
                // somebody's figure and has another number here.
                let orig = HOME_ORIG + kid;
                let owner = (0..K_MP_MAX_PLAYERS).find(|&p| self.mp.ctx[p].active && self.mp.ctx[p].body == Some(orig));
                let taken = owner.map(|p| self.mp.ctx[p].kid == self.mp.ctx[p].real_kid).unwrap_or(false);
                if taken {
                    let spare = HOME_SPARE + kid;
                    if !self.mp.spare_made[kid] {
                        self.mp.spare_made[kid] = true;
                        self.actors[spare] = Actor::new(kid as i32);
                        self.a_init_actor(spare, -1);
                    }
                    home = Some(spare);
                } else {
                    home = Some(orig);
                }
            }
            let home = home.unwrap();
            self.actors.swap(kid, home);
            self.actors[kid].number = kid as _;
            self.mp.slot_home[kid] = home;
        }
    }

    /// The figures that are not behind any actor number in this view; add
    /// those that are in the room being drawn.
    pub fn mp_add_puppets(&mut self, sorted: &mut Vec<usize>) {
        if !self.mp.dupes {
            return;
        }
        for p in 0..K_MP_MAX_PLAYERS {
            let c = &self.mp.ctx[p];
            if !c.active {
                continue;
            }
            let Some(home) = c.body else { continue };
            let at = self.mp_where_is(home);
            if self.mp_is_cast(at) {
                continue;
            }
            let b = &mut self.actors[at];
            if b.room != self.current_room || b.costume == 0 || !b.visible {
                continue;
            }
            b.need_redraw = true;
            sorted.push(at);
        }
    }

    /// With several players watching one room, each figure moves once a tick.
    pub fn mp_should_animate(&mut self, actor: usize) -> bool {
        let Some(owner) = self.mp_owner_of_body(actor) else {
            return self.mp.room_first_pass;
        };
        if !self.mp_is_cast(actor) {
            return false;
        }
        let mine = is_player(self.mp.cur) && owner as i32 == self.mp.cur;
        if self.mp.ctx[owner].animated_tick == self.mp.frame_counter || !(mine || self.mp.room_first_pass) {
            return false;
        }
        self.mp.ctx[owner].animated_tick = self.mp.frame_counter;
        true
    }

    /// Walking, by the same rule.
    fn mp_walk_kids(&mut self, p: usize) {
        if self.mp.room_first_pass {
            // Everybody in the room takes a step, except figures that
            // already did in their own player's turn.
            for i in 1..self.num_actors as usize {
                if !self.a_is_in_current_room(i) {
                    continue;
                }
                if let Some(owner) = self.mp_owner_of_body(i) {
                    if self.mp.ctx[owner].walked_tick == self.mp.frame_counter {
                        continue;
                    }
                    self.mp.ctx[owner].walked_tick = self.mp.frame_counter;
                }
                self.a_walk_actor(i);
            }
        } else {
            let c = &self.mp.ctx[p];
            if let Some(home) = c.body {
                if c.kid == c.real_kid && c.walked_tick != self.mp.frame_counter {
                    let at = self.mp_where_is(home);
                    if self.a_is_in_current_room(at) {
                        self.mp.ctx[p].walked_tick = self.mp.frame_counter;
                        self.a_walk_actor(at);
                    }
                }
            }
        }
    }

    fn mp_leave(&mut self, player: i32, keep_actor: bool) {
        if !is_player(player) || !self.mp.ctx[player as usize].active {
            return;
        }
        let p = player as usize;
        self.mp_swap_in(p);
        self.mp.cur = player;

        // Release anything a cutscene of this player was holding frozen.
        self.unfreeze_scripts();
        self.stop_talk();

        self.mp_hand_over_room_scripts();
        for i in 0..self.vm.slot.len() {
            if self.mp.owner[i] as i32 != player {
                continue;
            }
            let ss = &mut self.vm.slot[i];
            if ss.status != SS_DEAD && (ss.where_ != WIO_GLOBAL || is_interface_script(ss.number as i32)) {
                ss.status = SS_DEAD;
                ss.number = 0;
                ss.cutscene_override = 0;
            }
            // Story scripts this player set in motion carry on without them.
            self.mp.owner[i] = SHARED as i8;
        }

        // Whatever this player was carrying is left in a package outside
        // the mansion. Others playing the same kid keep what they carry.
        let kid = self.mp.ctx[p].kid;
        let real_kid = self.mp.ctx[p].real_kid;
        self.mp_hide_others_things(player);
        self.mp_pack_inventory(kid);
        self.mp_show_others_things(player);
        for i in 0..MAX_HELD_OBJECTS {
            if self.mp.holder[i] as i32 == player + 1 {
                self.mp.holder[i] = 0;
            }
        }

        if !keep_actor || kid == ACTOR_SUIT {
            self.a_stop_actor_moving(kid as usize);
            self.a_put_actor(kid as usize, 0, 0, 0);
        }
        if kid == ACTOR_SUIT {
            // The radiation suit goes back on its hook for the next kid.
            let st = self.get_state(OBJ_SUIT);
            self.put_state(OBJ_SUIT, st & !(K_OBJECT_STATE_INTRINSIC | K_OBJECT_STATE_UNTOUCHABLE));
        }

        self.mp_swap_out(p);
        self.view_free(p);
        {
            let c = &mut self.mp.ctx[p];
            c.active = false;
            c.in_cutscene = false;
            c.heard_talk = false;
        }
        if let Some(home) = self.mp.ctx[p].body {
            if self.mp.ctx[p].body_owned {
                self.mp_install_bodies(SHARED);
            } else if self.mp_instances_of(real_kid) > 0 {
                // The game's own actor stays behind only when nobody is
                // left to stand in for the kid.
                let at = self.mp_where_is(home);
                if self.actors[at].room != 0 {
                    self.a_put_actor(at, 0, 0, 0);
                }
            }
            self.mp.ctx[p].body = None;
            self.mp.ctx[p].body_owned = false;
        }
        self.mp_install_bodies(SHARED);
        if self.mp.director == player {
            self.mp.director = SHARED;
        }
        self.mp.cur = SHARED;
        if self.mp.host == player {
            self.mp.host = SHARED;
        }
        self.mp_pick_host();
        if real_kid == ACTOR_EDNA {
            // The game looks after Edna again: she goes back to her room.
            self.run_script(SCRIPT_EDNA_GOES_HOME, false, false, None, 0);
        }
        self.mp_render_lobby();

        let json = format!("{{\"ev\":\"left\",\"player\":{},\"kid\":{}}}", player, real_kid);
        self.mp_emit_event(&json);
    }

    // --- Network input ----------------------------------------------------

    fn command_size(t: u8) -> i32 {
        match t {
            b'J' => 3,
            b'L' | b'D' | b'Z' | b'G' => 2,
            b'R' => 3,
            b'X' | b'Q' => 5,
            b'S' => 7,
            b'M' => 7,
            b'K' => 3,
            _ => -1,
        }
    }

    /// Take what has arrived on stdin. With `wait`, block until something does.
    fn mp_poll_commands(&mut self, wait: bool) {
        let mut wait = wait;
        loop {
            let got = {
                let rx = self.mp.input.as_ref().expect("input");
                if wait {
                    rx.recv().ok()
                } else {
                    rx.try_recv().ok()
                }
            };
            wait = false;
            match got {
                // The server went away; there is nobody left to play for.
                Some(None) => std::process::exit(0),
                Some(Some(bytes)) => self.mp.in_buf.extend_from_slice(&bytes),
                None => break,
            }
        }
        self.mp_parse_commands();
    }

    fn mp_parse_commands(&mut self) {
        let mut pos = 0usize;
        while pos < self.mp.in_buf.len() {
            // In lock-step, what was sent after a tick was granted waits
            // for that tick to be over.
            if self.mp.step && self.mp.step_budget > 0 {
                break;
            }
            let buf_len = self.mp.in_buf.len();
            if self.mp.in_buf[pos] == b'T' {
                // 'T' player length text...
                if pos + 3 > buf_len || pos + 3 + self.mp.in_buf[pos + 2] as usize > buf_len {
                    break;
                }
                let player = self.mp.in_buf[pos + 1] as usize;
                let n = self.mp.in_buf[pos + 2] as usize;
                if player < K_MP_MAX_PLAYERS && self.mp.ctx[player].active {
                    let mut text = String::new();
                    for i in 0..n {
                        let ch = self.mp.in_buf[pos + 3 + i];
                        // Plain text only; '@' and control bytes mean things to the engine.
                        text.push(if (32..127).contains(&ch) && ch != b'@' { ch as char } else { ' ' });
                    }
                    self.mp.ctx[player].pending_say = text.trim().to_string();
                }
                pos += 3 + n;
                continue;
            }
            let size = Self::command_size(self.mp.in_buf[pos]);
            if size < 0 {
                // Lost sync; drop everything.
                pos = buf_len;
                break;
            }
            if pos + size as usize > buf_len {
                break;
            }
            let cmd: Vec<u8> = self.mp.in_buf[pos..pos + size as usize].to_vec();
            self.mp_handle_command(cmd[0], &cmd[1..]);
            pos += size as usize;
        }
        if pos > 0 {
            self.mp.in_buf.drain(..pos);
        }
    }

    fn mp_handle_command(&mut self, t: u8, p: &[u8]) {
        if t == b'G' {
            if self.mp.step {
                self.mp.step_budget += p[0] as i32;
            }
            return;
        }
        let player = p[0] as i32;
        if !is_player(player) {
            return;
        }
        let pi = player as usize;
        let active = self.mp.ctx[pi].active;
        let debug = self.mp.debug;

        match t {
            b'Z' => {
                if debug && active {
                    self.mp.ctx[pi].debug_death = true;
                }
            }
            b'R' => {
                // Testing aid: start a global script as this player.
                if debug && active {
                    self.mp.ctx[pi].debug_script = p[1] as i32;
                }
            }
            b'X' => {
                // Testing aid: drop a player's kid into a room, as a world script would.
                if debug && active {
                    let a = self.mp_actor_of(pi);
                    self.a_stop_actor_moving(a);
                    self.a_put_actor(a, p[2] as i32, p[3] as i32, p[1] as i32);
                }
            }
            b'Q' => {
                // Testing aid: report a player's state (0), a variable (1),
                // an object (2), an actor (3), a script (4) or the number a
                // player has in another's view (5).
                if !debug {
                    return;
                }
                let id = p[2] as i32 | (p[3] as i32) << 8;
                let mut json = String::new();
                if p[1] == 0 && active {
                    let a = self.mp_actor_of(pi);
                    let pos = self.a_get_real_pos(a);
                    let (kid, real_kid, kid_room, in_cutscene) = {
                        let c = &self.mp.ctx[pi];
                        (c.kid, c.real_kid, c.kid_room, c.in_cutscene)
                    };
                    let (user_put, sentence_num) = {
                        let v = self.mp.ctx[pi].view.as_ref();
                        (v.map(|v| v.user_put as i32).unwrap_or(0), v.map(|v| v.sentence_num as i32).unwrap_or(0))
                    };
                    json = format!(
                        "{{\"ev\":\"state\",\"player\":{},\"kid\":{},\"room\":{},\"view\":{},\"x\":{},\"y\":{},\"moving\":{},\"costume\":{},\"cutscene\":{},\"userput\":{},\"director\":{},\"sentences\":{},\"inv\":[",
                        player,
                        kid,
                        self.actors[a].room,
                        kid_room,
                        pos.x,
                        pos.y,
                        if self.actors[a].moving != 0 { 1 } else { 0 },
                        self.actors[a].costume,
                        if in_cutscene { 1 } else { 0 },
                        user_put,
                        self.mp.director,
                        sentence_num
                    );
                    let mut first = true;
                    for i in 0..self.num_inventory as usize {
                        let obj = self.inventory[i] as i32;
                        if obj != 0 && self.get_owner(obj) == kid && (!self.mp.dupes || kid != real_kid || self.mp_holder_of(obj, kid) == player) {
                            json += &format!("{}{}", if first { "" } else { "," }, obj);
                            first = false;
                        }
                    }
                    json += "]}";
                } else if p[1] == 1 && id < self.num_variables {
                    json = format!("{{\"ev\":\"var\",\"id\":{},\"value\":{}}}", id, self.scumm_vars[id as usize]);
                } else if p[1] == 2 && id > 0 && id < self.num_global_objects {
                    json = format!("{{\"ev\":\"obj\",\"id\":{},\"owner\":{},\"state\":{}}}", id, self.get_owner(id), self.get_state(id));
                } else if p[1] == 3 && id > 0 && id < self.num_actors as i32 {
                    let a = id as usize;
                    let pos = self.a_get_real_pos(a);
                    json = format!(
                        "{{\"ev\":\"actor\",\"id\":{},\"room\":{},\"x\":{},\"y\":{},\"costume\":{},\"moving\":{}}}",
                        id,
                        self.actors[a].room,
                        pos.x,
                        pos.y,
                        self.actors[a].costume,
                        if self.actors[a].moving != 0 { 1 } else { 0 }
                    );
                } else if p[1] == 5 && active && (id as usize) < K_MP_MAX_PLAYERS {
                    let cast = self.mp_compute_cast(player);
                    let mut slot = 0;
                    for n in FIRST_KID as usize..=LAST_KID as usize {
                        if cast[n] == id {
                            slot = n;
                        }
                    }
                    let name = if self.mp.ctx[id as usize].active { String::from_utf8_lossy(&self.mp.ctx[id as usize].name).into_owned() } else { String::new() };
                    json = format!("{{\"ev\":\"slot\",\"value\":{},\"name\":\"{}\"}}", slot, name);
                } else if p[1] == 4 {
                    let running = self.vm.slot.iter().any(|ss| ss.status != SS_DEAD && ss.where_ == WIO_GLOBAL && ss.number as i32 == id);
                    json = format!("{{\"ev\":\"script\",\"id\":{},\"running\":{}}}", id, if running { 1 } else { 0 });
                }
                if !json.is_empty() {
                    self.mp_emit_event(&json);
                }
            }
            b'S' => {
                // Testing aid: queue a sentence (verb, object A, object B) for a player.
                if debug && active {
                    if let Some(v) = self.mp.ctx[pi].view.as_mut() {
                        if (v.sentence_num as usize) < v.sentence.len() {
                            let n = v.sentence_num as usize;
                            v.sentence_num += 1;
                            let st = &mut v.plain.sentence[n];
                            st.verb = p[1];
                            st.object_a = p[2] as u16 | (p[3] as u16) << 8;
                            st.object_b = p[4] as u16 | (p[5] as u16) << 8;
                            st.preposition = (st.object_b != 0) as u8;
                            st.freeze_count = 0;
                        }
                    }
                }
            }
            b'J' => self.mp_join(player, p[1] as i32),
            b'L' => self.mp_leave(player, false),
            b'M' => {
                if !active {
                    return;
                }
                if let Some(v) = self.mp.ctx[pi].view.as_mut() {
                    v.mouse.x = (p[1] as u16 | (p[2] as u16) << 8) as i16;
                    v.mouse.y = (p[3] as u16 | (p[4] as u16) << 8) as i16;
                }
                if self.mp.director != SHARED && self.mp.director != player {
                    return;
                }
                // (The right button means "skip cutscene" to this engine, so it is not passed on.)
                if p[5] & 1 != 0 {
                    self.mp.ctx[pi].pending_left = true;
                }
            }
            b'K' => {
                if !active {
                    return;
                }
                // Escape would skip a cutscene; everybody watches those to the end.
                if p[1] == 27 || self.mp.director != SHARED {
                    return;
                }
                if self.mp.ctx[pi].pending_keys.len() < 16 {
                    self.mp.ctx[pi].pending_keys.push(p[1]);
                }
            }
            _ => {}
        }
    }

    fn mp_apply_input(&mut self, p: usize) {
        // Button bits: 1 = held down, 2 = clicked since the last frame.
        self.left_btn_pressed = if self.mp.ctx[p].pending_left { 3 } else { 0 };
        self.right_btn_pressed = if self.mp.ctx[p].pending_right { 3 } else { 0 };
        self.mp.ctx[p].pending_left = false;
        self.mp.ctx[p].pending_right = false;

        self.key_pressed = KeyState::default();
        if !self.mp.ctx[p].pending_keys.is_empty() {
            let k = self.mp.ctx[p].pending_keys.remove(0);
            self.key_pressed = KeyState { keycode: k as i32, ascii: k as u16, flags: 0 };
        }
    }

    // --- Main loop --------------------------------------------------------

    /// Run one engine tick for all players.
    pub fn mp_tick(&mut self, delta: i32) {
        if !self.mp.step {
            self.mp_poll_commands(false);
            self.mp_tick_inner(delta);
            return;
        }
        // Commands are only taken between granted ticks.
        self.mp_parse_commands();
        while self.mp.step_budget == 0 {
            self.mp_poll_commands(true);
        }
        self.mp.step_budget -= 1;
        self.mp_tick_inner(delta);
        let json = format!("{{\"ev\":\"tick\",\"left\":{}}}", self.mp.step_budget);
        self.mp_emit_event(&json);
    }

    fn mp_tick_inner(&mut self, delta: i32) {
        if self.mp.reset_requested {
            self.mp_emit_event("{\"ev\":\"reset\"}");
            std::process::exit(0);
        }

        // The world only moves while somebody is in it.
        if self.mp_num_players() == 0 {
            return;
        }

        let delta = delta.min(15);
        self.decrease_script_delay(delta);
        self.snd_update_music_timer();

        for i in 0..self.vm.slot.len() {
            self.vm.slot[i].didexec = false;
        }
        self.mp.room_done = [false; 256];

        self.mp.first_pass = true;
        self.mp_update_director();
        if self.mp.director != SHARED {
            // A cutscene is playing: the rest of the world holds still.
            let d = self.mp.director as usize;
            self.mp_run_pass(d, delta);
            if self.mp.ctx[d].in_cutscene {
                // Don't keep everybody waiting for a cutscene whose script died.
                let script = self.mp.ctx[d].cutscene_script;
                if script != 0 && !self.is_script_running(script) {
                    self.mp.ctx[d].cutscene_idle += 1;
                } else {
                    self.mp.ctx[d].cutscene_idle = 0;
                }
                if self.mp.ctx[d].cutscene_idle > 300 {
                    self.mp.ctx[d].in_cutscene = false;
                }
            }
        } else {
            // The host goes first so that world scripts see a stable order.
            if self.mp.host != SHARED {
                self.mp_run_pass(self.mp.host as usize, delta);
            }
            for p in 0..K_MP_MAX_PLAYERS {
                if p as i32 != self.mp.host && self.mp.ctx[p].active && self.mp.director == SHARED {
                    self.mp_run_pass(p, delta);
                }
                self.mp_update_director();
            }
        }

        if self.mp.director == SHARED {
            self.mp_check_deaths();
        }
        self.mp_check_ending(delta);

        self.scumm_loop_handle_sound();
        self.mp_emit_audio(delta);
        self.res_increase_expire_counter();
        self.mp_update_map();
        self.mp.frame_counter = self.mp.frame_counter.wrapping_add(1);
    }

    /// For the map: the whole of the current room's background, sent once,
    /// the first time somebody is in it. It is decoded the way
    /// `GdiV2::prepareDrawBitmap` does without a strip table: one column
    /// after the other, top to bottom, a dithered run repeating the colours
    /// of the column before.
    fn mp_send_room_picture(&mut self) {
        let room = self.current_room as usize;
        if room == 0 || self.mp.pictured[room] {
            return;
        }
        self.mp.pictured[room] = true;
        let Some(data) = self.get_resource_address(RT_ROOM, self.room_resource) else { return };
        let ptr = Ptr::new(data, self.im00_offs as usize);
        let (w, h) = (self.room_width.max(0) as usize, self.room_height.clamp(0, 128) as usize);
        let mut pixels = vec![0u8; w * h];
        let mut column = [0u8; 128];
        let (mut run, mut color, mut dither, mut src) = (1i32, 0u8, false, 0usize);
        for x in 0..w {
            for y in 0..h {
                run -= 1;
                if run == 0 {
                    let data = ptr.at(src);
                    src += 1;
                    dither = data & 0x80 != 0;
                    run = if dither { (data & 0x7f) as i32 } else { (data >> 4) as i32 };
                    color = self.room_palette[(data & 0x0f) as usize];
                    if run == 0 {
                        run = ptr.at(src) as i32;
                        src += 1;
                    }
                }
                if !dither {
                    column[y] = color;
                }
                pixels[y * w + x] = column[y];
            }
        }
        let hdr = [room as u8, w as u8, (w >> 8) as u8, h as u8, (h >> 8) as u8];
        self.mp_write_message(b'R', &hdr, &pixels);
    }

    /// Tell the server where every player's kid is and which rooms the
    /// players have been in, whenever that changes.
    fn mp_update_map(&mut self) {
        let mut changed = false;
        for p in 0..K_MP_MAX_PLAYERS {
            let c = &self.mp.ctx[p];
            let room = if c.active && c.kid != 0 && (1..256).contains(&c.kid_room) { c.kid_room } else { -1 };
            if room > 0 && !self.mp.visited[room as usize] {
                self.mp.visited[room as usize] = true;
                changed = true;
            }
            if self.mp.map_rooms[p] != room {
                self.mp.map_rooms[p] = room;
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let visited: Vec<String> = (1..256).filter(|&r| self.mp.visited[r]).map(|r| r.to_string()).collect();
        let players: Vec<String> = (0..K_MP_MAX_PLAYERS)
            .filter(|&p| self.mp.map_rooms[p] > 0)
            .map(|p| format!("[{},{}]", p, self.mp.map_rooms[p]))
            .collect();
        let json = format!("{{\"ev\":\"map\",\"visited\":[{}],\"players\":[{}]}}", visited.join(","), players.join(","));
        self.mp_emit_event(&json);
    }

    /// Both endings finish in a loop that waits for the "play again" key.
    /// Nobody here has that key: once the closing words have been up for a
    /// while, let the script go on to its restart, which starts a fresh world.
    fn mp_check_ending(&mut self, delta: i32) {
        let mut waiting = false;
        for ss in self.vm.slot.iter() {
            if ss.status == SS_DEAD || ss.where_ != WIO_GLOBAL {
                continue;
            }
            waiting |= ss.number as i32 == SCRIPT_WIN_ENDING && ss.offs >= WIN_ENDING_LOOP;
            waiting |= ss.number as i32 == SCRIPT_LOSE_ENDING && ss.offs >= LOSE_ENDING_LOOP;
        }
        if !waiting {
            self.mp.ending_time = 0;
            return;
        }
        self.mp.ending_time += delta;
        if self.mp.ending_time > ENDING_HOLD {
            self.scumm_vars[VAR_PLAY_AGAIN] = 1;
        }
    }

    // --- Sound ------------------------------------------------------------

    /// A sound is heard in the room of the player whose turn asked for it,
    /// or everywhere when it belongs to a cutscene or to the world at large.
    /// Sounds are queued by scripts and started at the end of the tick.
    pub fn mp_on_sound_queued(&mut self, sound: i32) {
        if self.mp.booting || !(0..=255).contains(&sound) {
            return;
        }
        let everywhere = self.mp.director != SHARED || !is_player(self.mp.cur);
        self.mp.sound_room[sound as usize] = if everywhere { 0 } else { self.current_room };
    }

    pub fn mp_on_sound_start(&mut self, sound: i32) {
        if self.mp.booting || !(0..=255).contains(&sound) {
            return;
        }
        self.mp.audio_room = self.mp.sound_room[sound as usize] as i32;
    }

    /// Produce the sound for the time that just passed and send it out as
    /// 16 bit mono. Nothing is sent while the game is silent.
    fn mp_emit_audio(&mut self, delta: i32) {
        if delta <= 0 {
            return;
        }
        let rate = MUSIC_SAMPLE_RATE as i32;
        self.mp.audio_frac += delta * rate;
        let frames = self.mp.audio_frac / 60;
        self.mp.audio_frac %= 60;
        if frames <= 0 {
            return;
        }

        let mut stereo = vec![0i16; frames as usize * 2];
        self.music_read_buffer(&mut stereo);

        let mut out = vec![0u8; frames as usize * 2];
        let (mut lo, mut hi) = (32767i32, -32768i32);
        for i in 0..frames as usize {
            let v = stereo[i * 2];
            lo = lo.min(v as i32);
            hi = hi.max(v as i32);
            out[i * 2] = (v as u16 & 0xFF) as u8;
            out[i * 2 + 1] = (v as u16 >> 8) as u8;
        }

        // A flat line is silence; let a little of it through so that a
        // sound ends cleanly, then stop sending.
        if hi - lo < 16 {
            self.mp.audio_quiet += 1;
            if self.mp.audio_quiet > 3 {
                return;
            }
        } else {
            self.mp.audio_quiet = 0;
        }

        let hdr = [self.mp.audio_room as u8, (rate & 0xFF) as u8, ((rate >> 8) & 0xFF) as u8];
        self.mp_write_message(b'A', &hdr, &out);
    }

    fn mp_run_pass(&mut self, p: usize, delta: i32) {
        let player = p as i32;
        self.mp_swap_in(p);
        self.mp.cur = player;
        self.mp_hide_others_things(player);

        self.talk_delay -= delta as i16;
        if self.talk_delay < 0 {
            self.talk_delay = 0;
        }

        let old_ego = self.scumm_vars[self.var_ego as usize];

        self.mp_follow_kid(p);

        if self.mp.ctx[p].debug_script != 0 {
            let script = self.mp.ctx[p].debug_script;
            self.mp.ctx[p].debug_script = 0;
            self.run_script(script, false, false, None, 0);
        }
        if self.mp.ctx[p].debug_death {
            self.mp.ctx[p].debug_death = false;
            self.scumm_vars[95] = 4;
            self.run_script(61, false, false, None, 0);
        }

        if self.mp.ctx[p].heard_talk {
            self.mp_hear_talk(p);
        }
        if !self.mp.ctx[p].pending_say.is_empty() {
            self.mp_say_typed(p);
        }

        self.display_dialog();

        self.mp_apply_input(p);
        self.mp_handle_package(p);
        if self.mp.ctx[p].kid == ACTOR_EDNA {
            self.mp_edna_verbs();
            self.mp_handle_capture(p);
        }
        self.process_input();
        self.scumm_loop_update_scumm_vars();

        self.run_all_scripts();
        self.check_exec_verbs();
        self.check_and_run_sentence_script();

        if self.mp.reset_requested {
            self.mp_show_others_things(player);
            self.mp_swap_out(p);
            self.mp.cur = SHARED;
            return;
        }

        let room = self.current_room as usize;
        self.mp.room_first_pass = !self.mp.room_done[room];
        self.mp.room_done[room] = true;

        if self.current_room != 0 {
            self.mp_send_room_picture();
            self.mp_walk_kids(p);
            self.move_camera();
            self.update_object_states();

            // Other players change things in this room behind our back, so
            // the whole view is drawn from scratch every frame.
            self.full_redraw = true;
            self.scumm_loop_handle_drawing();
            if self.current_room as i32 == ROOM_OUTSIDE && self.mp_package_count() > 0 {
                self.mp_draw_package();
            }
            self.scumm_loop_handle_actors();
            self.full_redraw = false;

            self.do_effect = false;
            self.screen_effect_flag = true;

            // Other players can hand us things (or take them) at any time.
            let sig = self.mp_inventory_signature();
            if sig != self.mp.ctx[p].inventory_signature {
                self.mp.ctx[p].inventory_signature = sig;
                let ego = self.scumm_vars[self.var_ego as usize];
                let count = self.get_inventory_count(ego);
                while self.inventory_offset > 0 && self.inventory_offset as i32 >= count {
                    self.inventory_offset -= 2;
                }
                self.redraw_v2_inventory();
            }

            let ego_changed = old_ego != self.scumm_vars[self.var_ego as usize];
            self.handle_mouse_over(ego_changed);
            self.mp_draw_package_sentence(p);
            if self.mp.ctx[p].kid == ACTOR_EDNA {
                self.mp_draw_capture_sentence(p);
            }
            self.update_palette();
        }

        // All players share one output screen; push this view to it in full.
        self.mp_push_strips();

        if self.current_room != 0 && self.mp.room_first_pass {
            self.play_actor_sounds();
        }

        let a = self.mp_actor_of(p);
        self.mp.ctx[p].kid_room = self.actors[a].room as i32;

        self.mp_emit_frame(player, false);
        if self.mp.director == player {
            // Everybody watches the cutscene.
            for q in 0..K_MP_MAX_PLAYERS {
                if q != p && self.mp.ctx[q].active {
                    self.mp_emit_frame(q as i32, true);
                }
            }
        }

        self.mp_show_others_things(player);
        self.mp_swap_out(p);
        self.mp.cur = SHARED;
        self.mp.first_pass = false;
        self.mp.room_first_pass = true;
    }

    // --- The package and what people carry ---------------------------------

    fn mp_package_count(&mut self) -> i32 {
        let mut n = 0;
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj != 0 && self.get_owner(obj) == PACKAGE_OWNER {
                n += 1;
            }
        }
        n
    }

    /// The game's own handler for putting on the radiation suit moves the
    /// kid into the suited actor, and then takes every other kid out of the
    /// game and destroys what they carry: fine with one player, not with
    /// several. Do the first half only, for the player who took the suit.
    pub fn mp_intercept_object_script(&mut self, object: i32, verb: i32) -> bool {
        if self.mp.booting || object != OBJ_SUIT || (verb != 11 && verb != 14) {
            return false;
        }
        if !is_player(self.mp.cur) {
            return false;
        }
        let p = self.mp.cur as usize;
        if self.mp.ctx[p].kid == ACTOR_SUIT || (self.get_state(OBJ_SUIT) & K_OBJECT_STATE_INTRINSIC) != 0 {
            return true;
        }

        let kid = self.mp.ctx[p].kid;
        let suit = ACTOR_SUIT as usize;
        self.a_set_actor_costume(suit, ACTOR_SUIT);
        self.a_put_actor(suit, 65, 56, self.current_room as i32);
        let bit = VAR_KID_FROZEN_BITS + ACTOR_SUIT;
        self.scumm_vars[(bit >> 4) as usize] &= !(1 << (bit & 0x0F));

        self.a_stop_actor_moving(kid as usize);
        self.a_put_actor(kid as usize, 0, 0, 0);
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj != 0 && self.get_owner(obj) == kid {
                self.put_owner(obj, ACTOR_SUIT);
            }
        }

        self.mp.ctx[p].kid = ACTOR_SUIT;
        self.mp.ctx[p].kid_room = self.current_room as i32;
        self.scumm_vars[self.var_ego as usize] = ACTOR_SUIT;
        self.scumm_vars[VAR_SUIT_KID] = kid;
        let st = self.get_state(OBJ_SUIT);
        self.put_state(OBJ_SUIT, st | K_OBJECT_STATE_INTRINSIC | K_OBJECT_STATE_UNTOUCHABLE);
        self.actor_follow_camera(ACTOR_SUIT);
        self.redraw_v2_inventory();
        true
    }

    /// Everything a kid carries goes into the package outside the mansion.
    fn mp_pack_inventory(&mut self, kid: i32) {
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj != 0 && self.get_owner(obj) == kid {
                self.put_owner(obj, PACKAGE_OWNER);
            }
        }
    }

    /// With several players per kid, who carries a thing the kid owns. A
    /// thing that reached the kid some other way than through one of its
    /// players goes to whoever picked that kid first.
    fn mp_holder_of(&mut self, obj: i32, kid: i32) -> i32 {
        if obj < 0 || obj as usize >= MAX_HELD_OBJECTS {
            return -1;
        }
        let p = self.mp.holder[obj as usize] as i32 - 1;
        if p >= 0 && self.mp.ctx[p as usize].active && self.mp.ctx[p as usize].kid == kid {
            return p;
        }
        for i in 0..K_MP_MAX_PLAYERS {
            if self.mp.ctx[i].active && self.mp.ctx[i].kid == kid {
                self.mp.holder[obj as usize] = i as u8 + 1;
                return i as i32;
            }
        }
        -1
    }

    /// The game knows what a kid carries by the kid's actor number. For the
    /// length of a player's turn, everything carried is put under the number
    /// its carrier has in that player's view, or out of sight if they have none.
    fn mp_hide_others_things(&mut self, _player: i32) {
        self.mp.moved.clear();
        self.mp.hide_active = false;
        if !self.mp.dupes {
            return;
        }
        self.mp.hide_active = true;
        self.mp.moved_cast = self.mp.cast;
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj == 0 {
                continue;
            }
            let owner = self.get_owner(obj);
            if owner < FIRST_KID || owner > LAST_KID {
                continue;
            }
            let carrier = self.mp_holder_of(obj, owner);
            let mut shown = ELSEWHERE_OWNER;
            for n in FIRST_KID..=LAST_KID {
                if carrier >= 0 && self.mp.moved_cast[n as usize] == carrier {
                    shown = n;
                }
            }
            self.mp.moved.push(Moved { obj, owner: owner as u8, shown: shown as u8 });
            if shown != owner {
                self.put_owner(obj, shown);
            }
        }
    }

    /// The end of that turn. Whatever is under a kid's number now belongs
    /// to the player who had that number: picked up, or handed over.
    fn mp_show_others_things(&mut self, _player: i32) {
        if !self.mp.dupes || !self.mp.hide_active {
            return;
        }
        self.mp.hide_active = false;
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj == 0 {
                continue;
            }
            let owner = self.get_owner(obj);
            if owner >= FIRST_KID && owner <= LAST_KID {
                let q = self.mp.moved_cast[owner as usize];
                if q >= 0 && self.mp.ctx[q as usize].active {
                    let real = self.mp.ctx[q as usize].real_kid;
                    self.put_owner(obj, real);
                    if (obj as usize) < MAX_HELD_OBJECTS {
                        self.mp.holder[obj as usize] = q as u8 + 1;
                    }
                }
            } else if owner == ELSEWHERE_OWNER {
                for j in 0..self.mp.moved.len() {
                    let m = self.mp.moved[j];
                    if m.obj == obj && m.shown as i32 == ELSEWHERE_OWNER {
                        self.put_owner(obj, m.owner as i32);
                    }
                }
            }
        }
        self.mp.moved.clear();
    }

    /// The game's death script takes a kid's costume away and then destroys
    /// what the kid carried. Get in first, so that the things end up in the
    /// package.
    pub fn mp_on_kid_dying(&mut self, actor: i32) {
        if self.mp.booting || actor < FIRST_KID || actor > ACTOR_SUIT {
            return;
        }
        if self.mp.dupes && actor <= LAST_KID {
            // Remember under which number the game saw this player die.
            let dying = self.mp_owner_of_body(actor as usize);
            let who = dying.map(|p| p as i32).unwrap_or(-1);
            if let Some(p) = dying {
                self.mp.ctx[p].died_as = actor;
            }
            // Their things go into the package. During a player's turn the
            // things under this number are theirs alone.
            for i in 0..self.num_inventory as usize {
                let obj = self.inventory[i] as i32;
                if obj != 0 && self.get_owner(obj) == actor && (self.mp.hide_active || self.mp_holder_of(obj, actor) == who) {
                    self.put_owner(obj, PACKAGE_OWNER);
                }
            }
            return;
        }
        self.mp_pack_inventory(actor);
    }

    /// The package stands on the ground with its bottom edge at a fixed spot.
    fn mp_draw_package(&mut self) {
        if self.mp.package_sprite.is_empty() {
            // No sprite learnt: a plain brown box.
            for y in 0..PACKAGE_HEIGHT {
                for x in 0..PACKAGE_WIDTH {
                    let edge = x == 0 || y == 0 || x == PACKAGE_WIDTH - 1 || y == PACKAGE_HEIGHT - 1;
                    let color = if edge { 0 } else { 6 };
                    let off = self.mp_main_px(PACKAGE_LEFT + x, PACKAGE_TOP + y);
                    self.virtscr[0].pixels[off] = color;
                    self.virtscr[0].back_buf[off] = color;
                }
            }
            return;
        }
        let left = PACKAGE_LEFT + (PACKAGE_WIDTH - self.mp.package_w) / 2;
        let top = PACKAGE_TOP + PACKAGE_HEIGHT - self.mp.package_h;
        for y in 0..self.mp.package_h {
            for x in 0..self.mp.package_w {
                let color = self.mp.package_sprite[(y * self.mp.package_w + x) as usize];
                if color == 0xFF {
                    continue;
                }
                let off = self.mp_main_px(left + x, top + y);
                self.virtscr[0].pixels[off] = color;
                self.virtscr[0].back_buf[off] = color;
            }
        }
    }

    fn mp_mouse_over_package(&self) -> bool {
        let x = self.mouse.x as i32 + self.virtscr[0].xstart as i32;
        let y = self.mouse.y as i32 - self.virtscr[0].topline as i32;
        let w = if self.mp.package_sprite.is_empty() { PACKAGE_WIDTH } else { self.mp.package_w };
        let h = if self.mp.package_sprite.is_empty() { PACKAGE_HEIGHT } else { self.mp.package_h };
        let left = PACKAGE_LEFT + (PACKAGE_WIDTH - w) / 2;
        let top = PACKAGE_TOP + PACKAGE_HEIGHT - h;
        x >= left - 2 && x < left + w + 2 && y >= top - 2 && y < top + h + 2
    }

    // --- Edna mode ----------------------------------------------------------

    /// The player who is Nurse Edna, if anybody is.
    pub fn mp_edna_player(&self) -> Option<usize> {
        if !self.mp.edna_mode {
            return None;
        }
        (0..K_MP_MAX_PLAYERS).find(|&p| self.mp.ctx[p].active && self.mp.ctx[p].real_kid == ACTOR_EDNA)
    }

    /// A player takes Edna over: whatever the game had her doing stops.
    fn mp_edna_takes_over(&mut self) {
        for script in EDNA_AI_SCRIPTS {
            self.stop_script(script);
        }
        for v in [119, 125, 126] {
            self.scumm_vars[v] = 0;
        }
    }

    /// While a player is Edna the game does not move her on its own. Its
    /// scripts for that are not started; the one that sends her back to
    /// her room after taking a kid to the dungeon puts her there at once.
    pub fn mp_edna_script_blocked(&mut self, script: i32) -> bool {
        // Weird Ed never catches Edna. Whom he is after is never her (see
        // mp_ed_target); with nobody to go after he lets it be.
        if ED_CAPTURE_SCRIPTS.contains(&script) && self.mp_edna_player().is_some() {
            let target = if script == 116 { self.scumm_vars[self.var_ego as usize] } else { self.scumm_vars[VAR_ED_TARGET] };
            if !(FIRST_KID..=LAST_KID).contains(&target) {
                return true;
            }
        }
        // The Green Tentacle lets Edna by without being fed.
        if script == SCRIPT_TENTACLE_GUARD && self.scumm_vars[self.var_ego as usize] == ACTOR_EDNA && self.mp_edna_player().is_some() {
            return true;
        }
        if !EDNA_AI_SCRIPTS.contains(&script) || self.mp_edna_player().is_none() {
            return false;
        }
        if script == SCRIPT_EDNA_GOES_HOME {
            let a = ACTOR_EDNA as usize;
            self.a_stop_actor_moving(a);
            self.actors[a].room = ROOM_EDNA as u8;
            // Where the game puts her when she catches somebody in her room.
            self.a_put_actor(a, 34, 64, ROOM_EDNA);
            // Her player's view goes there too.
            if let Some(edna) = self.mp_edna_player() {
                self.mp.ctx[edna].follow_kid = true;
            }
        }
        true
    }

    /// Whether a script may not move this actor: Edna, while a player is
    /// her, is moved only by that player and by the game's cutscenes with
    /// her in them; not by doors other kids walk through, say.
    pub fn mp_edna_held(&self, actor: usize) -> bool {
        if actor != ACTOR_EDNA as usize {
            return false;
        }
        let Some(edna) = self.mp_edna_player() else { return false };
        let slot = self.current_script as usize;
        let Some(ss) = self.vm.slot.get(slot) else { return false };
        if self.mp.owner[slot] as i32 == edna as i32 {
            return false;
        }
        !(ss.where_ == WIO_GLOBAL && EDNA_CUTSCENES.contains(&(ss.number as i32)))
    }

    /// Edna's verbs: all of a kid's but Pick up, with Capture in its place.
    /// The game sets up its verbs again now and then, so this is done on
    /// every one of her turns.
    fn mp_edna_verbs(&mut self) {
        for i in 1..self.num_verbs {
            if self.verbs[i as usize].verbid as i32 == VERB_PICK_UP {
                self.verbs[i as usize].verbid = VERB_CAPTURE as u16;
                self.res_create_resource(RT_VERB, i, b"Capture\0".to_vec());
                self.draw_verb(i, 0);
            }
        }
    }

    /// The kid under the mouse in the room, if any.
    fn mp_kid_under_mouse(&mut self) -> i32 {
        if self.find_virt_screen(self.mouse.y as i32) != Some(MAIN_SCREEN) {
            return 0;
        }
        let vs = &self.virtscr[MAIN_SCREEN];
        let x = self.mouse.x as i32 + vs.xstart as i32;
        let y = self.mouse.y as i32 - vs.topline as i32;
        let kid = self.get_actor_from_pos(x, y);
        if (FIRST_KID..=LAST_KID).contains(&kid) && self.actors[kid as usize].room == self.current_room {
            kid
        } else {
            0
        }
    }

    /// With Capture chosen, the sentence line names the kid under the
    /// mouse, as it names things: "Capture Dave".
    fn mp_draw_capture_sentence(&mut self, p: usize) {
        let capturing = self.user_put > 0
            && (self.user_state & USERSTATE_IFACE_SENTENCE) != 0
            && self.scumm_vars[self.var_sentence_verb as usize] == VERB_CAPTURE;
        let kid = if capturing { self.mp_kid_under_mouse() } else { 0 };
        let before = self.mp.ctx[p].capture_hover;
        self.mp.ctx[p].capture_hover = kid;
        if kid == 0 {
            if before != 0 {
                // Back to whatever the game had on the line.
                self.draw_sentence();
            }
            return;
        }
        let name: Vec<u8> = match self.mp_name_of(kid as usize) {
            Some(n) => n,
            None => match self.get_resource_address(RT_ACTOR_NAME, kid) {
                Some(d) => d.iter().copied().take_while(|&c| c != 0 && c != b'@').collect(),
                None => return,
            },
        };
        let mut text = b"Capture ".to_vec();
        text.extend(name.iter().copied().take_while(|&c| c != 0));
        text.push(0);
        let (topline, w) = (self.virtscr[2].topline as i16, self.virtscr[2].w as i16);
        self.restore_background(Rect::new(0, topline, w - 1, topline + 8), 0);
        self.string[2].charset = 1;
        self.string[2].ypos = topline;
        self.string[2].xpos = 0;
        self.string[2].right = w - 1;
        self.string[2].color = 13;
        self.draw_string(2, &text);
    }

    /// What a script writes to a variable. Weird Ed's scripts name whoever
    /// is playing as the intruder he is after; when that is Edna, he goes
    /// after the kid nearest to him instead, or nobody.
    pub fn mp_ed_target(&mut self, var: u32, value: i32) -> i32 {
        if var as usize != VAR_ED_TARGET || value != ACTOR_EDNA || self.mp_edna_player().is_none() {
            return value;
        }
        // (A kid he has already caught still counts: he may be on his way
        // to the dungeon with them.)
        match self.mp_kid_closest_to(ACTOR_ED, true) {
            0 => 0xFF,
            kid => kid,
        }
    }

    /// Weird Ed, looking for whom to catch, does not see Edna.
    pub fn mp_edna_unseen_by(&self, looker: i32, actor: i32) -> bool {
        looker == ACTOR_ED && actor == ACTOR_EDNA && self.mp_edna_player().is_some()
    }

    /// The kid nearest to an actor, in the same room (and, unless asked
    /// otherwise, not caught already).
    fn mp_kid_closest_to(&mut self, actor: i32, caught_too: bool) -> i32 {
        let room = self.actors[actor as usize].room;
        let mut best = (0, i32::MAX);
        for kid in FIRST_KID..=LAST_KID {
            if room == 0 || self.actors[kid as usize].room != room || (!caught_too && self.mp_is_caught(kid)) {
                continue;
            }
            let a = self.a_get_real_pos(actor as usize);
            let b = self.a_get_real_pos(kid as usize);
            let d = self.get_dist(a.x as i32, a.y as i32, b.x as i32, b.y as i32);
            if d < best.1 {
                best = (kid, d);
            }
        }
        best.0
    }

    fn mp_is_caught(&self, kid: i32) -> bool {
        let bit = BITVAR_CAUGHT + kid;
        (self.scumm_vars[(bit >> 4) as usize] & (1 << (bit & 15))) != 0
    }

    /// Capture: with that verb chosen, a click on a kid sends Edna after
    /// them; when she reaches them the game's own scene of her taking a kid
    /// to the dungeon plays.
    fn mp_handle_capture(&mut self, p: usize) {
        let clicked = (self.left_btn_pressed & 2) != 0 && self.user_put > 0;
        let edna = ACTOR_EDNA;
        if clicked && self.scumm_vars[self.var_sentence_verb as usize] == VERB_CAPTURE {
            {
                let kid = self.mp_kid_under_mouse();
                if kid != 0 && self.actors[kid as usize].room == self.actors[edna as usize].room && !self.mp_is_caught(kid) {
                    // This click is ours, not the game's.
                    self.left_btn_pressed = 0;
                    self.mp.ctx[p].capture_target = kid;
                    self.scumm_vars[self.var_sentence_verb as usize] = self.scumm_vars[self.var_backup_verb as usize];
                    self.draw_sentence();
                    self.walk_actor_to_actor(edna, kid, 2);
                    return;
                }
            }
        }
        let kid = self.mp.ctx[p].capture_target;
        if kid == 0 {
            return;
        }
        // Anything else the player does, or the kid getting away, calls it off.
        if clicked || self.user_put <= 0 || self.actors[kid as usize].room != self.actors[edna as usize].room || self.mp_is_caught(kid) {
            self.mp.ctx[p].capture_target = 0;
            return;
        }
        if self.get_obj_act_to_obj_act_dist(edna, kid) <= 2 {
            self.mp.ctx[p].capture_target = 0;
            self.a_stop_actor_moving(edna as usize);
            self.scumm_vars[VAR_CAPTURED_KID] = kid;
            self.run_script(SCRIPT_CAPTURE, false, false, None, 0);
        } else if self.actors[edna as usize].moving == 0 {
            self.walk_actor_to_actor(edna, kid, 2);
        }
    }

    /// The package is used the way things in the game are: a click on it
    /// puts it in the sentence line after the chosen verb, and a second
    /// click (on it or on the line) carries the sentence out. "Pick up" or
    /// "Open" walks the kid over, and on arrival everything in it goes to
    /// that kid.
    fn mp_handle_package(&mut self, p: usize) {
        if self.current_room as i32 != ROOM_OUTSIDE || self.mp_package_count() == 0 {
            self.mp.ctx[p].want_package = false;
            self.mp_package_noun(p, false);
            return;
        }

        let kid = self.mp.ctx[p].kid;
        let a = kid as usize;
        let clicked = (self.left_btn_pressed & 2) != 0;

        if clicked && self.user_put > 0 {
            let noun = self.mp.ctx[p].package_noun;
            let line = self.virtscr[2].topline as i32;
            let on_line = self.mouse.y as i32 >= line && (self.mouse.y as i32) < line + 8;
            let over = self.mp_mouse_over_package();
            self.mp.ctx[p].want_package = false;
            if over && !noun {
                // This click is ours, not the game's.
                self.left_btn_pressed = 0;
                self.scumm_vars[self.var_sentence_object1 as usize] = 0;
                self.scumm_vars[self.var_sentence_object2 as usize] = 0;
                self.scumm_vars[self.var_sentence_preposition as usize] = 0;
                self.mp_package_noun(p, true);
                return;
            }
            if noun && (over || on_line) {
                self.left_btn_pressed = 0;
                let verb = self.scumm_vars[self.var_sentence_verb as usize];
                self.scumm_vars[self.var_sentence_verb as usize] = self.scumm_vars[self.var_backup_verb as usize];
                self.mp_package_noun(p, false);
                self.mp.ctx[p].want_package = verb == VERB_PICK_UP || verb == VERB_OPEN;
                self.a_start_walk_actor(a, PACKAGE_X, PACKAGE_Y, -1);
                return;
            }
            // Any other click makes another sentence.
            self.mp_package_noun(p, false);
        }

        if !self.mp.ctx[p].want_package || self.actors[a].moving != 0 {
            return;
        }
        self.mp.ctx[p].want_package = false;

        let pos = self.a_get_real_pos(a);
        if (pos.x as i32 - PACKAGE_X).abs() > 4 || (pos.y as i32 - PACKAGE_Y).abs() > 6 {
            return;
        }

        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj != 0 && self.get_owner(obj) == PACKAGE_OWNER {
                self.put_owner(obj, kid);
            }
        }
        self.mp.ctx[p].pending_say = String::from("Somebody left their things here. Mine now.");
    }

    /// Put the package in the current player's sentence line, or take it out.
    fn mp_package_noun(&mut self, p: usize, on: bool) {
        if self.mp.ctx[p].package_noun == on {
            return;
        }
        self.mp.ctx[p].package_noun = on;
        if !on {
            self.draw_sentence();
        }
    }

    /// The game draws its sentence line without the package: put it back.
    fn mp_draw_package_sentence(&mut self, p: usize) {
        if !self.mp.ctx[p].package_noun || self.user_put <= 0 || (self.user_state & USERSTATE_IFACE_SENTENCE) == 0 {
            return;
        }
        let slot = self.get_verb_slot(self.scumm_vars[self.var_sentence_verb as usize], 0);
        let mut text: Vec<u8> = match self.get_resource_address(RT_VERB, slot) {
            Some(d) => d.iter().copied().take_while(|&c| c != 0).collect(),
            None => return,
        };
        text.extend_from_slice(b" package\0");

        let (topline, w) = (self.virtscr[2].topline as i16, self.virtscr[2].w as i16);
        self.restore_background(Rect::new(0, topline, w - 1, topline + 8), 0);
        self.string[2].charset = 1;
        self.string[2].ypos = topline;
        self.string[2].xpos = 0;
        self.string[2].right = w - 1;
        self.string[2].color = 13;
        self.draw_string(2, &text);
    }

    fn mp_inventory_signature(&mut self) -> u32 {
        let ego = self.scumm_vars[self.var_ego as usize];
        let mut sig: u32 = 2166136261;
        for i in 0..self.num_inventory as usize {
            let obj = self.inventory[i] as i32;
            if obj != 0 && self.get_owner(obj) == ego {
                sig = (sig ^ obj as u32).wrapping_mul(16777619);
            }
        }
        sig
    }

    // --- Output -----------------------------------------------------------

    fn mp_write_message(&mut self, t: u8, hdr: &[u8], data: &[u8]) {
        let len = (1 + hdr.len() + data.len()) as u32;
        let mut msg = Vec::with_capacity(5 + hdr.len() + data.len());
        msg.extend_from_slice(&len.to_le_bytes());
        msg.push(t);
        msg.extend_from_slice(hdr);
        msg.extend_from_slice(data);
        if let Some(out) = self.mp.out.as_mut() {
            if out.write_all(&msg).is_err() {
                // Nobody is reading any more.
                std::process::exit(0);
            }
        }
    }

    pub fn mp_emit_event(&mut self, json: &str) {
        self.mp_write_message(b'E', &[], json.as_bytes());
    }

    fn mp_emit_frame(&mut self, player: i32, spectating: bool) {
        let pal = self.system_palette;
        if !self.mp.palette_sent || pal != self.mp.last_palette {
            self.mp.last_palette = pal;
            self.mp.palette_sent = true;
            self.mp_write_message(b'P', &[], &pal);
        }

        let cursor = !spectating && self.cursor.state > 0 && self.user_put > 0;
        let hdr = [player as u8, cursor as u8, self.current_room, 0];
        let screen = std::mem::take(&mut self.screen);
        self.mp_write_message(b'F', &hdr, &screen);
        self.screen = screen;
    }
}

fn open_fd3() -> std::fs::File {
    // File descriptor 3 is handed to us by whoever started the engine.
    std::fs::OpenOptions::new().write(true).open("/dev/fd/3").expect("the engine needs an output pipe on file descriptor 3")
}
