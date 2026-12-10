// Functions actor.rs calls but does not define, exactly as it calls them.

// util.cpp (free functions)
pub fn new_dir_to_old_dir(dir: i32) -> i32;
pub fn old_dir_to_new_dir(dir: i32) -> i32;

// resource
fn get_resource_address(&mut self, type_: i32, idx: i32) -> Option<ResData>;
fn res_set_data(&mut self, type_: i32, idx: i32, data: Vec<u8>);
fn ensure_resource_loaded(&mut self, type_: i32, idx: i32);
fn get_class(&mut self, obj: i32, cls: i32) -> bool;
fn get_object_or_actor_xy(&mut self, object: i32, x: &mut i32, y: &mut i32) -> i32; // int &x, int &y out parameters
fn get_object_or_actor_width(&mut self, object: i32, width: &mut i32) -> i32; // int &width out parameter

// script
fn stop_script(&mut self, script: i32);
fn run_script(&mut self, script: i32, freeze_resistant: bool, recursive: bool, lvarptr: Option<&[i32]>); // the defaulted `cycle` argument is not passed

// gfx
fn test_gfx_usage_bit(&mut self, strip: i32, bit: i32) -> bool;
fn test_gfx_any_usage_bits(&mut self, strip: i32) -> bool;
fn test_gfx_other_usage_bits(&mut self, strip: i32, bit: i32) -> bool;
fn clear_gfx_usage_bit(&mut self, strip: i32, bit: i32);
fn gdi_reset_background(&mut self, top: i32, bottom: i32, strip: i32); // Gdi::resetBackground

// costume
fn cr_set_costume(&mut self, costume: i32, shadow: i32);
fn cr_set_palette(&mut self, palette: &[u16]); // called with &[u16; 256]
fn cr_set_facing(&mut self, a: usize); // actor index
fn cr_draw_costume(&mut self, vs: usize, num_strips: i32, a: usize, draw_to_back_buf: bool) -> u8; // vs = virtscreen index, a = actor index
fn cl_load_costume(&mut self, id: i32);
fn cl_costume_decode_data(&mut self, a: usize, frame: i32, usemask: u32); // a = actor index
fn cl_increase_anims(&mut self, a: usize) -> bool; // a = actor index

// sound
fn snd_start_sound(&mut self, sound: i32); // Sound::startSound, the HE arguments are not passed
fn snd_stop_talk_sound(&mut self);

// text
fn convert_message_to_string(&mut self, msg: &[u8], dst: &mut [u8], dst_size: i32) -> i32; // called with a &mut Vec<u8> taken out of self.charset_buffer
fn display_dialog(&mut self);
fn restore_charset_bg(&mut self);

// mp / core
fn mp_is_room_viewed(&mut self, room: i32) -> bool; // ScummEngine::mpIsRoomViewed (scumm.cpp)
fn mp_mark_actor_moved(&mut self, actor: i32); // MPHost::markActorMoved
fn mp_on_actor_talk(&mut self);
fn mp_on_kid_dying(&mut self, n: i32);
fn mp_name_of(&mut self, n: usize) -> Option<Vec<u8>>; // n = actor index
fn mp_should_animate(&mut self, n: usize) -> bool; // n = actor index
fn mp_add_puppets(&mut self, sorted: &mut Vec<usize>);

// Fields of other modules' types
// VirtScreen.xstart: u16            (read with `as i32`)
// Gdi.num_strips: i32               (read with `as i32`)
// Gdi.num_z_buffer: i32             (read with `as i32`)
// CostumeRenderer.actor_id: u8
// CostumeRenderer.actor_x: i32
// CostumeRenderer.actor_y: i32
// CostumeRenderer.zbuf: u8
// CostumeRenderer.scale_x: u8
// CostumeRenderer.scale_y: u8
// CostumeRenderer.shadow_mode: u8
// CostumeRenderer.draw_top: i32
// CostumeRenderer.draw_bottom: i32
// Sound.digi_snd_mode: u8
// StringTab.color: u8               (read with `as u8`)
// StringTab.no_talk_anim: bool
