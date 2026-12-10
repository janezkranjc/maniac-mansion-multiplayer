// Functions script.rs calls but does not define, exactly as it calls them.

// --- mp.rs (MPHost hooks; slot numbers are i32) ---
fn mp_on_script_start(&mut self, slot: i32, where_: u8, parent_slot: i32);
fn mp_intercept_object_script(&mut self, object: i32, verb: i32) -> bool;
fn mp_slot_visible(&mut self, slot: i32, script_number: i32) -> bool;
fn mp_slot_is_mine(&mut self, slot: i32) -> bool;
fn mp_slot_in_freeze_scope(&mut self, slot: i32) -> bool;
fn mp_slot_runs_now(&mut self, slot: i32) -> bool;
fn mp_room_visible_elsewhere(&mut self, room: i32) -> bool;
fn mp_is_booting(&mut self) -> bool;
fn mp_is_talk_verb(&mut self, verbid: i32) -> bool;
fn mp_on_talk_verb(&mut self);
fn mp_request_reset(&mut self);
fn mp_on_cutscene(&mut self, slot: i32);
fn mp_on_end_cutscene(&mut self);
fn mp_set_chain_parent(&mut self, slot: i32);

// --- core ---
fn rnd_get_random_number(&mut self, max: u32) -> u32;

// --- resource.rs ---
fn get_resource_address(&mut self, type_: i32, idx: i32) -> Option<ResData>;
fn ensure_resource_loaded(&mut self, type_: i32, idx: i32);
fn load_ptr_to_resource(&mut self, type_: i32, idx: i32, source: Option<&[u8]>); // None = nullptr: read the string at the script pointer
fn res_set_data(&mut self, type_: i32, idx: i32, data: Vec<u8>);
fn res_create_resource(&mut self, type_: i32, idx: i32, data: Vec<u8>);
fn res_nuke_resource(&mut self, type_: i32, idx: i32);
fn res_lock(&mut self, type_: i32, idx: i32);
fn res_unlock(&mut self, type_: i32, idx: i32);
fn read_index_file(&mut self); // ScummEngine_v2::readIndexFile
fn load_charset(&mut self, no: i32); // ScummEngine_v2::loadCharset
fn start_scene(&mut self, room: i32, a: Option<usize>, b: i32); // a: actor index, None = nullptr
fn where_is_object(&mut self, object: i32) -> i32;
fn get_object_index(&mut self, object: i32) -> i32;
fn get_obcd_offs(&mut self, object: i32) -> u32;
fn get_obcd_from_object(&mut self, obj: i32) -> Option<Ptr>; // v0CheckInventory dropped
fn get_object_xy_pos(&mut self, object: i32, x: &mut i32, y: &mut i32); // getObjectXYPos(object, x, y)
fn get_object_xy_pos_dir(&mut self, object: i32, x: &mut i32, y: &mut i32, dir: &mut i32); // getObjectXYPos(object, x, y, dir)
fn get_obj_x(&mut self, obj: i32) -> i32;
fn get_obj_y(&mut self, obj: i32) -> i32;
fn get_obj_act_to_obj_act_dist(&mut self, a: i32, b: i32) -> i32;
fn actor_to_obj(&mut self, actor: i32) -> i32;
fn get_state(&mut self, obj: i32) -> i32;
fn put_state(&mut self, obj: i32, state: i32);
fn get_owner(&mut self, obj: i32) -> i32;
fn put_owner(&mut self, obj: i32, owner: i32);
fn set_owner_of(&mut self, obj: i32, owner: i32);
fn clear_owner_of(&mut self, obj: i32);
fn add_object_to_inventory(&mut self, obj: u32, room: u32);
fn add_object_to_draw_que(&mut self, object: i32);
fn clear_draw_object_queue(&mut self);
fn process_draw_que(&mut self);
fn mark_object_rect_as_dirty(&mut self, obj: i32);
fn find_object(&mut self, x: i32, y: i32) -> i32;
fn set_object_name(&mut self, obj: i32);
fn new_dir_to_old_dir(dir: i32) -> i32; // free function (util.cpp)

// --- gfx.rs ---
fn init_screens(&mut self, b: i32, h: i32);
fn reset_palette(&mut self, is_boot_up: bool);
fn set_shake(&mut self, mode: i32);
fn restore_background(&mut self, rect: Rect, backcolor: u8);
fn redraw_bg_areas(&mut self);
fn get_current_lights(&mut self) -> i32;
fn draw_flashlight(&mut self);
fn pal_manipulate(&mut self);
fn fade_in(&mut self, effect: i32);
fn pan_camera_to(&mut self, x: i32, y: i32);
fn set_camera_at(&mut self, pos_x: i32, pos_y: i32);
fn set_camera_at_ex(&mut self, at: i32);
fn set_camera_follows(&mut self, a: usize, set_camera: bool); // a: actor index
fn actor_follow_camera(&mut self, act: i32);

// --- actor.rs ---
fn Actor::new(id: i32) -> Actor; // Actor_v2(vm, id)
fn a_init_actor(&mut self, n: usize, mode: i32);
fn a_put_actor(&mut self, n: usize, x: i32, y: i32, room: i32); // the 3 argument overload putActor(x, y, room)
fn a_start_walk_actor(&mut self, n: usize, x: i32, y: i32, dir: i32);
fn a_adjust_xy_to_be_in_box(&mut self, n: usize, dst_x: i32, dst_y: i32) -> AdjustBoxResult;
fn a_set_direction(&mut self, n: usize, direction: i32);
fn a_face_to_object(&mut self, n: usize, obj: i32);
fn a_animate_actor(&mut self, n: usize, anim: i32);
fn a_set_actor_costume(&mut self, n: usize, c: i32);
fn a_set_palette(&mut self, n: usize, idx: i32, val: i32);
fn a_get_pos(&mut self, n: usize) -> Point;
fn a_get_facing(&mut self, n: usize) -> i32;
fn a_get_elevation(&mut self, n: usize) -> i32;
fn a_set_elevation(&mut self, n: usize, new_elevation: i32);
fn a_is_in_current_room(&mut self, n: usize) -> bool;
fn deref_actor(&mut self, id: i32) -> usize; // derefActor(id, ".."): panics on an invalid actor
fn deref_actor_safe(&mut self, id: i32) -> Option<usize>;
fn is_valid_actor(&mut self, id: i32) -> bool;
fn get_actor_from_pos(&mut self, x: i32, y: i32) -> i32;
fn actor_talk(&mut self, msg: &[u8]); // msg includes the terminating 0
fn set_actor_redraw_flags(&mut self);
fn reset_actor_bgs(&mut self);
fn process_actors(&mut self);
fn set_box_flags(&mut self, box_: i32, val: i32);

// --- text.rs ---
fn draw_sentence(&mut self); // ScummEngine_v2::drawSentence (string.cpp)
fn redraw_v2_inventory(&mut self);
fn redraw_verbs(&mut self);
fn draw_verb(&mut self, verb: i32, mode: i32); // ttsAction dropped
fn verb_mouse_over(&mut self, verb: i32);
fn kill_verb(&mut self, slot: i32);
fn get_verb_slot(&mut self, id: i32, mode: i32) -> i32;
fn init_v2_mouse_over(&mut self);
fn clear_clicked_status(&mut self);

// --- sound.rs ---
fn snd_start_sound(&mut self, sound: i32); // the HE arguments dropped
fn snd_stop_sound(&mut self, sound: i32);
fn snd_stop_all_sounds(&mut self);
fn snd_is_sound_running(&mut self, sound: i32) -> i32;
fn snd_process_sound(&mut self);

// --- fields of other modules' types that script.rs relies on ---
// Res.types[type as usize]: has `.size() -> usize` and is indexable by usize, giving an entry with `.address: Option<ResData>`
//     (_res->_types[type][idx]._address; the same Rc that get_resource_address returns while the resource stays loaded)
// ObjectData.obj_nr: u16, .x_pos: i16, .y_pos: i16, .walk_x: i16, .walk_y: i16, .width: u16, .height: u16, .fl_object_index: u8
// Actor.room: u8, .moving: u8, .walkbox: u8, .costume: u16, .number: u8, .talk_color: u8, .sound: [u16; 32]
// AdjustBoxResult.x: i16, .y: i16
// VerbSlot.cur_rect: Rect, .old_rect: Rect, .verbid: u16, .color: u8, .hicolor: u8, .dimcolor: u8, .r#type: u8,
//     .charset_nr: u8, .curmode: u8, .saveid: u16, .key: u8, .center: bool, .prep: u8, .imgindex: u16, .orig_left: i16
// StringTab.xpos: i16, .ypos: i16, .right: i16, .color: u8, .center: bool, .overhead: bool,
//     .default: StringSlot { xpos: i16, ypos: i16, right: i16, height: i16, color: u8, center: bool, charset: u8 }
// VirtScreen.topline: i32 (any integer), .w: u16 (any integer), .xstart: integer
// CameraData.cur: Point, .dest: Point, .last: Point, .left_trigger: i32, .right_trigger: i32, .follows: u8, .mode: u8
// Flashlight.x_strips: u16, .y_strips: u16
// Cursor.state: i8, .animate: u8
