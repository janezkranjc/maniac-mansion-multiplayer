// Scumm fields read or written by actor.rs

// --- owned by actor.rs ---
pub actors: Vec<Actor>, // = (0..25).map(Actor::new).collect(); then a_init_actor(i, -1) for every i, as ScummEngine::resetScumm does. The host may append more.
pub extra_box_flags: Vec<u16>, // = vec![0; 65]   (uint16 _extraBoxFlags[65]; room loading clears it)

// --- owned by others ---
pub num_actors: u8, // = 25
pub current_room: u8, // = 0
pub class_data: Vec<u32>, // = vec![0; 780] (_numGlobalObjects)
pub scumm_vars: Vec<i32>, // = vec![0; 800]
pub var_ego: u8, // = 0 (v2)
pub var_talk_actor: u8, // = 41 (v2)
pub var_have_msg: u8, // = 3 (v2)
pub var_charcount: u8, // = 7 (v2)
pub var_always_redraw_actors: u8, // = 0xFF (never set in v2)
pub ego_positioned: bool, // = false
pub current_script: u8, // = 0xFF
pub fast_mode: u8, // = 0
pub full_redraw: bool, // = false
pub screen_start_strip: i32, // = 0
pub charset_buffer: Vec<u8>, // = vec![0; 512]   (byte _charsetBuffer[512])
pub charset_buf_pos: i32, // = 0
pub charset_color: u8, // = 0
pub actor_to_print_str_for: u8, // = 0
pub keep_text: bool, // = false
pub use_talk_anims: bool, // = false
pub talk_delay: i16, // = 0
pub have_msg: u8, // = 0
pub have_actor_speech_msg: bool, // = false
pub string: Vec<StringTab>, // _string[6]
pub virtscr: Vec<VirtScreen>, // _virtscr[4]
pub gdi: Gdi, // = Gdi::new()
pub costume_renderer: CostumeRenderer, // = CostumeRenderer::new()
pub sound: Sound, // = Sound::new()
