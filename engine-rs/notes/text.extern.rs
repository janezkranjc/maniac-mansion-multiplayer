// Functions text.rs calls but does not define, exactly as called.

// gfx
fn find_virt_screen(&mut self, y: i32) -> Option<usize>; // index into self.virtscr, which is also VirtScreen::number
fn mark_rect_as_dirty(&mut self, virt: i32, left: i32, right: i32, top: i32, bottom: i32, dirtybit: i32); // the int overload; the Common::Rect overload is spelled out by the caller
fn restore_background(&mut self, rect: Rect, backcolor: u8);
fn restore_charset_bg(&mut self); // gfx.cpp ScummEngine::restoreCharsetBg

// resource
fn get_resource_address(&mut self, r#type: i32, idx: i32) -> Option<ResData>;
fn get_resource_size(&mut self, r#type: i32, idx: i32) -> i32;
fn res_nuke_resource(&mut self, r#type: i32, idx: i32);
fn res_create_resource(&mut self, r#type: i32, idx: i32, data: Vec<u8>);
fn load_charset(&mut self, no: i32); // resource_v2.cpp ScummEngine_v2::loadCharset (only from init_charset)
fn get_obj_or_actor_name(&mut self, obj: i32) -> Option<Ptr>;
fn get_inventory_count(&mut self, owner: i32) -> i32;
fn find_inventory(&mut self, owner: i32, index: i32) -> i32;
fn where_is_object(&mut self, object: i32) -> i32; // only from set_verb_object
fn find_object_in_room(&mut self, fo: &mut FindObjectInRoom, find_what: u8, object: u32, room: u32); // only from set_verb_object
fn get_obcd_offs(&mut self, object: i32) -> u32; // only from set_verb_object

// script
fn read_var(&mut self, var: u32) -> i32;
fn run_input_script(&mut self, click_area: i32, val: i32, mode: i32); // script.cpp ScummEngine_v2::runInputScript (holds the mp talk-verb hook)
fn draw_preposition(&mut self, index: i32); // script_v2.cpp; appends to self.sentence_buf
fn abort_cutscene(&mut self);
fn set_talk_speed(&mut self, talkspeed: i32); // scumm.cpp ScummEngine::setTalkSpeed (writes the "talkspeed" setting)

// actor
fn actor_talk(&mut self, msg: &[u8]);
fn stop_talk(&mut self);
fn get_talking_actor(&mut self) -> i32;
fn deref_actor_safe(&mut self, n: i32) -> Option<usize>;
fn a_start_anim_actor(&mut self, n: usize, frame: i32); // Actor::startAnimActor
fn a_run_actor_talk_script(&mut self, n: usize, f: i32); // Actor::runActorTalkScript

// sound
fn snd_talk_sound(&mut self, offset: u32, length: u32, mode: i32, channel: i32); // Sound::talkSound; only for text code 10, which v2 scripts cannot produce: a stub will do

// Fields of other modules' types
// VirtScreen.pixels: Vec<u8>   (indexed as y * pitch + x, plus xstart where the C++ uses getPixels())
// VirtScreen.pitch, .w, .h, .topline, .xstart: any integer type (always cast with `as`)
// VirtScreen.has_two_buffers: bool
// Surface.pixels: Vec<u8>, .pitch, .h: any integer type   (self.text_surface)
// Actor.charset: u8
// Actor.talk_start_frame: u8
// Sound.digi_snd_mode: any integer type
// ObjectData.obj_nr: u16
// FindObjectInRoom: Default, .obim: Option<Ptr>
