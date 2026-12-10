// Functions resource.rs calls but does not define, exactly as it calls them.

// --- script.rs ---
fn refresh_script_pointer(&mut self);
fn res_str_len(&mut self, src: Option<&[u8]>) -> i32; // resStrLen; None = nullptr (string at the script pointer)
fn is_script_in_use(&self, script: i32) -> bool;
fn run_exit_script(&mut self);
fn run_entry_script(&mut self);
fn run_script(&mut self, script: i32, freeze_resistant: bool, recursive: bool, lvarptr: Option<&[i32]>, cycle: i32); // called as run_script(5, false, false, None, 0)
fn kill_scripts_and_resources(&mut self);
fn stop_object_script(&mut self, script: i32);
fn run_inventory_script(&mut self, i: i32); // ScummEngine_v2::runInventoryScript

// --- text.rs ---
fn reset_sentence(&mut self); // ScummEngine_v2::resetSentence
fn charset_get_cur_id(&self) -> i32; // _charset->getCurID(); only from is_resource_in_use

// --- actor.rs ---
fn deref_actor_safe(&self, n: i32) -> Option<usize>;
fn stop_talk(&mut self);
fn show_actors(&mut self);
fn is_costume_in_use(&mut self, i: i32) -> bool;
fn a_hide_actor(&mut self, n: usize);
fn a_class_changed(&mut self, n: usize, cls: i32, value: bool);
fn a_is_in_current_room(&self, n: usize) -> bool;
fn a_get_real_pos(&self, n: usize) -> Point;
fn a_get_room(&self, n: usize) -> i32;
fn a_get_facing(&self, n: usize) -> i32;
fn a_get_actor_name(&mut self, n: usize) -> Option<Ptr>;
fn a_adjust_xy_to_be_in_box(&mut self, n: usize, dst_x: i32, dst_y: i32) -> AdjustBoxResult;

// --- gfx.rs ---
fn fade_out(&mut self, effect: i32);
fn set_dirty_colors(&mut self, min: i32, max: i32);
fn init_bg_buffers(&mut self, height: i32);
fn set_gfx_usage_bit(&mut self, strip: i32, bit: i32);
fn gdi_room_changed(&mut self, roomptr: &Ptr); // GdiV2::roomChanged(byte *roomptr)
fn gdi_draw_bitmap(&mut self, ptr: &Ptr, vs: usize, x: i32, y: i32, width: i32, height: i32, stripnr: i32, numstrip: i32, flag: u8); // vs = index into self.virtscr (0 = kMainVirtScreen)

// --- sound.rs ---
fn snd_is_sound_in_use(&mut self, sound: i32) -> bool; // only from is_resource_in_use

// --- mp.rs ---
fn mp_room_visible_elsewhere(&self, room: i32) -> bool;

// --- other modules' types and fields relied on ---
// VerbSlot: Default                       (allocate_arrays builds num_verbs default slots)
// Actor.room: u8
// Actor.width: u32
// AdjustBoxResult.x: i16, AdjustBoxResult.y: i16
// CameraData.cur: Point, CameraData.dest: Point, CameraData.mode: u8 (set to 1 = kNormalCameraMode)
// VmState.slot: Vec<ScriptSlot> (indexable by usize)
// ScriptSlot.r#where: u8                  (C++ `where`; read as `.r#where as i32`)
// ScriptSlot.number: u16
