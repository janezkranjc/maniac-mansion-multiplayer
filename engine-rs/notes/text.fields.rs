// Scumm fields read or written by text.rs.

// --- owned by text.rs (types defined there) ---
pub charset: CharsetRenderer, // = CharsetRenderer::new()
pub string: [StringTab; 6], // = [StringTab::default(); 6]  (resetScumm fills the `default` parts)
pub verbs: Vec<VerbSlot>, // = vec![VerbSlot::default(); 100]  (calloc(_numVerbs))
pub mouse_over_boxes_v2: [V2MouseoverBox; 7], // = [V2MouseoverBox::default(); 7]
pub mouse_over_box_v2: i8, // = 0  (init_v2_mouse_over sets -1)
pub hi_lite_color_verb_arrow: u8, // = 0x0E
pub hi_lite_color_inv_sentence: u8, // = 0x0E
pub inventory_offset: u16, // = 0
pub sentence_buf: Vec<u8>, // = Vec::new()  (Common::String _sentenceBuf, bytes without terminator)
pub verb_mouse_over: u16, // = 0
pub cursor: Cursor, // = Cursor::default()  (the constructor then sets cursor.animate = 1, scumm.cpp:2112)
pub key_pressed: KeyState, // = KeyState::default()
pub mouse: Point, // = Point::default()
pub virtual_mouse: Point, // = Point::default()
pub mouse_and_keyboard_stat: u16, // = 0
pub left_btn_pressed: u8, // = 0
pub right_btn_pressed: u8, // = 0
pub have_msg: u8, // = 0
pub talk_delay: i16, // = 0
pub default_text_speed: u16, // = 0  (resetScumm sets 6)
pub charset_color_map: [u8; 16], // = [0; 16]
pub charset_color: u8, // = 0
pub charset_data: [[u8; 16]; 23], // = [[0; 16]; 23]
pub charset_buf_pos: i32, // = 0
pub charset_buffer: [u8; 512], // = [0; 512]
pub keep_text: bool, // = false
pub msg_count: u8, // = 0
pub next_left: i32, // = 0
pub next_top: i32, // = 0
pub have_actor_speech_msg: bool, // = false
pub use_talk_anims: bool, // = false

// --- other modules' fields ---
pub virtscr: [VirtScreen; 4], // gfx
pub text_surface: Surface, // gfx: Graphics::Surface _textSurface (pixels, pitch, h used)
pub actors: Vec<Actor>, // actor
pub sound: Sound, // sound
pub objs: Vec<ObjectData>, // resource: _objs
pub scumm_vars: Vec<i32>, // = vec![0; 800]
pub num_verbs: i32, // = 100
pub num_local_objects: i32, // = 0  (set by the index reader)
pub screen_width: i32, // = 320
pub screen_height: i32, // = 200
pub screen_top: i32, // = 0
pub user_put: i8, // = 0
pub user_state: u16, // = 0
pub complete_screen_redraw: bool, // = false
pub snap_scroll: bool, // = false
pub var_ego: u8, // = 0
pub var_charcount: u8, // = 7
pub var_keypress: u8, // = 39
pub var_cutsceneexit_key: u8, // = 40
pub var_sentence_verb: u8, // = 26
pub var_sentence_object1: u8, // = 27
pub var_sentence_object2: u8, // = 28
pub var_sentence_preposition: u8, // = 29
