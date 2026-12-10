// Functions gfx.rs calls but does not define.

fn get_resource_address(&mut self, type_: i32, idx: i32) -> Option<ResData>;
fn get_millis(&mut self) -> u32; // _system->getMillis()
fn rnd_get_random_number(&mut self, max: u32) -> u32; // _rnd.getRandomNumber(max)
fn wait_for_timer(&mut self, quarter_frames: i32, freeze_mac_gui: bool); // ScummEngine::waitForTimer (scumm.cpp), all C++ arguments passed
fn run_script(&mut self, script: i32, freeze_resistant: bool, recursive: bool, lvarptr: Option<&[i32]>, cycle: i32); // all C++ arguments passed, cycle = 0
fn run_inventory_script_ex(&mut self, i: i32); // ScummEngine_v2::runInventoryScriptEx
fn start_scene(&mut self, room: i32, a: Option<usize>, b: i32); // Actor *a as the actor's index, nullptr = None
fn draw_room_objects(&mut self, arg: i32);
fn a_is_in_current_room(&self, n: usize) -> bool; // Actor::isInCurrentRoom
fn a_get_room(&self, n: usize) -> i32; // Actor::getRoom
fn a_get_pos(&self, n: usize) -> Point; // Actor::getPos

// Fields of other modules' types
// Actor.number: u8
// Actor.need_redraw: bool
// CharsetRenderer.has_mask: bool
// CharsetRenderer.str: Rect
// CharsetRenderer.left: i32
// CharsetRenderer.text_screen_id: any integer type (used `as usize`)   (VirtScreenNumber _textScreenID)
// StringTab.xpos: i16 (used `as i32`)
// StringTab.ypos: i16 (used `as i32`)
