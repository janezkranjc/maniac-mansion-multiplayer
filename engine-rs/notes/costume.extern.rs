// Functions costume.rs calls but does not define.

impl Scumm {
    fn get_resource_address(&mut self, r#type: i32, idx: i32) -> Option<ResData>;
    fn get_current_lights(&self) -> i32; // ScummEngine_v2/ScummEngine::getCurrentLights
    fn mark_rect_as_dirty(&mut self, virt: i32, left: i32, right: i32, top: i32, bottom: i32, dirtybit: i32); // virt: VirtScreenNumber as i32 (kMainVirtScreen = 0)
    fn a_get_facing(&self, n: usize) -> i32; // Actor::getFacing
    fn a_is_in_current_room(&self, n: usize) -> bool; // Actor::isInCurrentRoom

    // Gdi::getMaskBuffer(x, y, z). C++ returns
    //     getResourceAddress(rtBuffer, 9) + x + y * _numStrips + _imgBufOffs[z]
    // What costume.rs needs is that pointer as a signed byte offset into the
    // mask storage, i.e. exactly `x + y * num_strips + img_buf_offs[z]`
    // (x is a strip number here; y may be negative, the result then too --
    // such bytes are never read). The bytes are then read from
    // `self.gdi.mask_buffer[offset]`.
    // Only called from Scumm::cr_get_mask_buffer(); only read in Scumm::cr_mask_read().
    fn gdi_get_mask_buffer(&self, x: i32, y: i32, z: i32) -> i32;
}

// util.cpp, a free function in C++ and called as a free function
fn new_dir_to_old_dir(dir: i32) -> i32;

// Fields of other modules' types relied on (integer fields are always read
// with `as i32`/`as isize`, so their exact integer type does not matter):
// Actor.costume: u16
// Actor.cost: CostumeData
// CostumeData.curpos: [u16; 16]
// CostumeData.start: [u16; 16]
// CostumeData.end: [u16; 16]
// CostumeData.frame: [u16; 16]
// CostumeData.stopped: u16
// CostumeData.anim_counter: u16
// CostumeData.sound_counter: u8
// VirtScreen.pixels: Vec<u8>     // the whole surface; pixel (x, y) of the screen is at y * pitch + xstart + x (VirtScreen::getPixels)
// VirtScreen.back_buf: Vec<u8>   // same layout (VirtScreen::getBackPixels); empty when the screen has none
// VirtScreen.pitch: i32
// VirtScreen.w: i16
// VirtScreen.h: i16
// VirtScreen.xstart: u16
// Gdi.mask_buffer: Vec<u8>       // the C++ rtBuffer 9 resource: all z-planes, see gdi_get_mask_buffer above
