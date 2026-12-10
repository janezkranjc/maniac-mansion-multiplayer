//! Port of gfx.cpp / gfx.h (GdiV2, virtual screens, dirty strips, screen
//! effects), camera.cpp (old camera), palette.cpp (16 colour EGA) and
//! usage_bits.cpp, for Maniac Mansion v2 DOS only.

use crate::*;

// Camera modes
const K_NORMAL_CAMERA_MODE: u8 = 1;
const K_FOLLOW_ACTOR_CAMERA_MODE: u8 = 2;
const K_PANNING_CAMERA_MODE: u8 = 3;

// VirtScreenNumber
const K_MAIN_VIRT_SCREEN: i32 = 0;
const K_TEXT_VIRT_SCREEN: i32 = 1;
const K_VERB_VIRT_SCREEN: i32 = 2;
const K_BANNER_VIRT_SCREEN: i32 = 3;

const CHARSET_MASK_TRANSPARENCY: u8 = 0xFD;

const USAGE_BIT_DIRTY: i32 = 96;
const USAGE_BIT_RESTORED: i32 = 95;

const LIGHTMODE_ROOM_LIGHTS_ON: i32 = 1 << 1;
const LIGHTMODE_FLASHLIGHT_ON: i32 = 1 << 2;

// Gdi::DrawBitmapFlags
#[allow(dead_code)]
const DB_ALLOW_MASK_OR: u8 = 1 << 0;
#[allow(dead_code)]
const DB_DRAW_MASK_ON_ALL: u8 = 1 << 1;
const DB_OBJECT_MODE: u8 = 2 << 2;

const K_PICTURE_DELAY: i32 = 4;

const NUM_SHAKE_POSITIONS: u32 = 8;

struct TransitionEffect {
    num_of_iterations: u8,
    delta_table: [i8; 16], // four times l / t / r / b
    strip_table: [u8; 16], // ditto
}

static TRANSITION_EFFECTS: [TransitionEffect; 6] = [
    // Iris effect (looks like an opening/closing camera iris)
    TransitionEffect {
        num_of_iterations: 13,
        delta_table: [1, 1, -1, 1, -1, 1, -1, -1, 1, -1, -1, -1, 1, 1, 1, -1],
        strip_table: [0, 0, 39, 0, 39, 0, 39, 24, 0, 24, 39, 24, 0, 0, 0, 24],
    },
    // Box wipe (a box expands from the upper-left corner to the lower-right corner)
    TransitionEffect {
        num_of_iterations: 25,
        delta_table: [0, 1, 2, 1, 2, 0, 2, 1, 2, 0, 2, 1, 0, 0, 0, 0],
        strip_table: [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 255, 0, 0, 0],
    },
    // Box wipe (a box expands from the lower-right corner to the upper-left corner)
    TransitionEffect {
        num_of_iterations: 25,
        delta_table: [-2, -1, 0, -1, -2, -1, -2, 0, -2, -1, -2, 0, 0, 0, 0, 0],
        strip_table: [39, 24, 39, 24, 39, 24, 39, 24, 38, 24, 38, 24, 255, 0, 0, 0],
    },
    // Inverse box wipe
    TransitionEffect {
        num_of_iterations: 25,
        delta_table: [0, -1, -2, -1, -2, 0, -2, -1, -2, 0, -2, -1, 0, 0, 0, 0],
        strip_table: [0, 24, 39, 24, 39, 0, 39, 24, 38, 0, 38, 24, 255, 0, 0, 0],
    },
    // Inverse iris effect, specially tailored for V1/V2 games
    TransitionEffect {
        num_of_iterations: 9,
        delta_table: [-1, -1, 1, -1, -1, 1, 1, 1, -1, -1, -1, 1, 1, -1, 1, 1],
        strip_table: [7, 7, 32, 7, 7, 8, 32, 8, 7, 8, 7, 8, 32, 7, 32, 8],
    },
    // Horizontal wipe (a box expands from left to right side). For MM NES
    TransitionEffect {
        num_of_iterations: 16,
        delta_table: [2, 0, 2, 0, 2, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        strip_table: [0, 0, 0, 15, 1, 0, 1, 15, 255, 0, 0, 0, 255, 0, 0, 0],
    },
];

static TABLE_EGA_PALETTE: [u8; 48] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0xAA, 0x00, 0xAA, 0x00, 0x00, 0xAA, 0xAA,
    0xAA, 0x00, 0x00, 0xAA, 0x00, 0xAA, 0xAA, 0x55, 0x00, 0xAA, 0xAA, 0xAA,
    0x55, 0x55, 0x55, 0x55, 0x55, 0xFF, 0x55, 0xFF, 0x55, 0x55, 0xFF, 0xFF,
    0xFF, 0x55, 0x55, 0xFF, 0x55, 0xFF, 0xFF, 0xFF, 0x55, 0xFF, 0xFF, 0xFF,
];

static V2_FWD_CURVE_DATA: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x0F, 0xFF,
    0x00, 0x00, 0xFF, 0xFF,
    0x00, 0x0F, 0xFF, 0xFF,
    0x00, 0xFF, 0xFF, 0xFF,
    0x0F, 0xFF, 0xFF, 0xFF,
    0x0F, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF,
];

static V2_BKWD_CURVE_DATA: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00,
    0xFF, 0x00, 0x00, 0x00,
    0xFF, 0xFF, 0x00, 0x00,
    0xFF, 0xFF, 0x00, 0x00,
    0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0xFF,
];

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// Camera state data
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraData {
    pub cur: Point,
    pub dest: Point,
    pub accel: Point,
    pub last: Point,
    pub left_trigger: i32,
    pub right_trigger: i32,
    pub follows: u8,
    pub mode: u8,
    pub moving_to_actor: bool,
}

impl CameraData {
    pub fn new() -> CameraData {
        CameraData::default()
    }

    pub fn reset(&mut self) {
        *self = CameraData::default();
    }
}

/// `Graphics::Surface`, 8 bit, as far as the engine needs it. Used for the
/// text surface (`_textSurface`).
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub w: i16,
    pub h: i16,
    pub pitch: i32,
    pub pixels: Vec<u8>,
}

impl Surface {
    pub fn new() -> Surface {
        Surface::default()
    }

    /// `Graphics::Surface::create(w, h, CLUT8)`: allocates zeroed pixels.
    pub fn create(&mut self, w: i16, h: i16) {
        self.w = w;
        self.h = h;
        self.pitch = w as i32;
        self.pixels = vec![0; (w as i32 * h as i32) as usize];
    }

    /// `Graphics::Surface::free()`
    pub fn free(&mut self) {
        *self = Surface::default();
    }

    /// `getBasePtr(x, y)`: offset into `pixels`.
    pub fn get_base_ptr(&self, x: i32, y: i32) -> usize {
        (y * self.pitch + x) as usize
    }
}

/// A virtual screen. `pixels` and `back_buf` are what the C++ keeps in the
/// rtBuffer resources `number + 1` and `number + 5`; "pointers" into them
/// are offsets.
#[derive(Clone, Debug)]
pub struct VirtScreen {
    // Graphics::Surface
    pub w: i16,
    pub h: i16,
    pub pitch: i32,
    pub pixels: Vec<u8>,

    pub number: i32,
    pub topline: u16,
    pub xstart: u16,
    pub has_two_buffers: bool,
    /// Empty when the C++ `backBuf` is null.
    pub back_buf: Vec<u8>,
    pub tdirty: [u16; 80 + 1],
    pub bdirty: [u16; 80 + 1],
}

impl Default for VirtScreen {
    fn default() -> VirtScreen {
        VirtScreen::new()
    }
}

impl VirtScreen {
    pub fn new() -> VirtScreen {
        VirtScreen {
            w: 0,
            h: 0,
            pitch: 0,
            pixels: Vec::new(),
            number: K_MAIN_VIRT_SCREEN,
            topline: 0,
            xstart: 0,
            has_two_buffers: false,
            back_buf: Vec::new(),
            tdirty: [0; 81],
            bdirty: [0; 81],
        }
    }

    pub fn clear(&mut self) {
        self.number = K_MAIN_VIRT_SCREEN;
        self.topline = 0;
        self.xstart = 0;
        self.has_two_buffers = false;
        self.back_buf = Vec::new();
        self.tdirty = [0; 81];
        self.bdirty = [0; 81];
    }

    pub fn set_dirty_range(&mut self, top: i32, bottom: i32) {
        for i in 0..80 + 1 {
            self.tdirty[i] = top as u16;
            self.bdirty[i] = bottom as u16;
        }
    }

    /// Offset into `pixels` of screen position (x, y), `xstart` included.
    pub fn get_pixels(&self, x: i32, y: i32) -> usize {
        (y * self.pitch + (self.xstart as i32 + x)) as usize
    }

    /// Offset into `back_buf` of screen position (x, y), `xstart` included.
    /// (The C++ returns null without a back buffer; check `back_buf.is_empty()`.)
    pub fn get_back_pixels(&self, x: i32, y: i32) -> usize {
        (y * self.pitch + (self.xstart as i32 + x)) as usize
    }

    /// `Graphics::Surface::getBasePtr(x, y)`: offset into `pixels` (or
    /// `back_buf`) of buffer position (x, y), `xstart` not included.
    pub fn get_base_ptr(&self, x: i32, y: i32) -> usize {
        (y * self.pitch + x) as usize
    }
}

/// For V2 games, offsets into the room graphics are cached, to speed up things.
#[derive(Clone, Debug)]
pub struct StripTable {
    pub offsets: [i32; 160],
    pub run: [i32; 160],
    pub color: [i32; 160],
    pub zoffsets: [i32; 120],
    pub zrun: [i32; 120],
}

impl Default for StripTable {
    fn default() -> StripTable {
        StripTable::new()
    }
}

impl StripTable {
    pub fn new() -> StripTable {
        StripTable { offsets: [0; 160], run: [0; 160], color: [0; 160], zoffsets: [0; 120], zrun: [0; 120] }
    }
}

/// `Gdi` + `GdiV2`.
#[derive(Clone, Debug)]
pub struct Gdi {
    pub palette_mod: u8,
    pub transparent_color: u8,
    pub decomp_shr: u8,
    pub decomp_mask: u8,
    pub vert_strip_next_inc: u32,
    pub zbuffer_disabled: bool,
    /// Flag which is true when an object is being rendered, false otherwise.
    pub object_mode: bool,
    pub distaff: bool,
    pub num_z_buffer: i32,
    pub img_buf_offs: [i32; 8],
    pub num_strips: i32,
    /// GdiV2::_roomStrips
    pub room_strips: Option<Box<StripTable>>,
    /// The mask (z-plane) buffers: what the C++ keeps in resource
    /// (rtBuffer, 9). `get_mask_buffer` returns offsets into it.
    pub mask_buffer: Vec<u8>,
}

impl Default for Gdi {
    fn default() -> Gdi {
        Gdi::new()
    }
}

impl Gdi {
    pub fn new() -> Gdi {
        Gdi {
            palette_mod: 0,
            transparent_color: 255,
            decomp_shr: 0,
            decomp_mask: 0,
            vert_strip_next_inc: 0,
            zbuffer_disabled: false,
            object_mode: false,
            distaff: false,
            num_z_buffer: 0,
            img_buf_offs: [0; 8],
            num_strips: 0,
            room_strips: None,
            mask_buffer: Vec::new(),
        }
    }
}

/// `ScummEngine_v5::_flashlight`. `buffer` is an offset into the main
/// virtual screen's `pixels`.
#[derive(Clone, Copy, Debug)]
pub struct Flashlight {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub buffer: Option<usize>,
    pub x_strips: u16,
    pub y_strips: u16,
    pub erase_flag: bool,
}

impl Default for Flashlight {
    fn default() -> Flashlight {
        Flashlight::new()
    }
}

impl Flashlight {
    /// As after the `ScummEngine_v2` constructor.
    pub fn new() -> Flashlight {
        Flashlight { x: 0, y: 0, w: 0, h: 0, buffer: None, x_strips: 6, y_strips: 4, erase_flag: false }
    }
}

// ---------------------------------------------------------------------------
// Static helpers
// ---------------------------------------------------------------------------

fn blit(dst: &mut [u8], dst_off: usize, dst_pitch: i32, src: &[u8], src_off: usize, src_pitch: i32, w: i32, h: i32) {
    assert!(w > 0);
    assert!(h > 0);
    let w = w as usize;
    let mut d = dst_off;
    let mut s = src_off;
    for _ in 0..h {
        dst[d..d + w].copy_from_slice(&src[s..s + w]);
        d += dst_pitch as usize;
        s += src_pitch as usize;
    }
}

fn fill(dst: &mut [u8], dst_off: usize, dst_pitch: i32, color: u16, w: i32, h: i32) {
    assert!(h > 0);
    let w = w as usize;
    let mut d = dst_off;
    for _ in 0..h {
        dst[d..d + w].fill(color as u8);
        d += dst_pitch as usize;
    }
}

fn copy8_col(dst: &mut [u8], dst_off: usize, dst_pitch: i32, src: &[u8], src_off: usize, height: i32) {
    let mut d = dst_off;
    let mut s = src_off;
    let mut height = height;
    loop {
        dst[d..d + 8].copy_from_slice(&src[s..s + 8]);
        d += dst_pitch as usize;
        s += dst_pitch as usize;
        height -= 1;
        if height == 0 {
            break;
        }
    }
}

fn clear8_col(dst: &mut [u8], dst_off: usize, dst_pitch: i32, height: i32) {
    let mut d = dst_off;
    let mut height = height;
    loop {
        dst[d..d + 8].fill(0);
        d += dst_pitch as usize;
        height -= 1;
        if height == 0 {
            break;
        }
    }
}

/// `_system->copyRectToScreen(src, pitch, x, y, w, h)` onto the 320x200 picture.
fn copy_rect_to_screen(screen: &mut [u8], src: &[u8], src_off: usize, pitch: i32, x: i32, y: i32, w: i32, h: i32) {
    assert!(x >= 0 && x < 320);
    assert!(y >= 0 && y < 200);
    assert!(h > 0 && y + h <= 200);
    assert!(w > 0 && x + w <= 320);
    let w = w as usize;
    let mut s = src_off;
    let mut d = (y * 320 + x) as usize;
    for _ in 0..h {
        screen[d..d + w].copy_from_slice(&src[s..s + w]);
        s += pitch as usize;
        d += 320;
    }
}

impl Scumm {
    fn gfx_var(&self, v: u8) -> i32 {
        self.scumm_vars[v as usize]
    }

    // -----------------------------------------------------------------------
    // Gdi
    // -----------------------------------------------------------------------

    pub fn gdi_init(&mut self) {
        self.gdi.num_strips = self.screen_width / 8;
    }

    /// `GdiV2::roomChanged`
    pub fn gdi_room_changed(&mut self, roomptr: &Ptr) {
        let table = self.gdi.room_strips.take();
        let src = roomptr.add(roomptr.le16(0x0A) as usize);
        let table = self.gdi_generate_strip_table(&src, self.room_width, self.room_height, table);
        self.gdi.room_strips = Some(table);
    }

    /// `Gdi::loadTiles`: nothing for this game.
    pub fn gdi_load_tiles(&mut self, _roomptr: &Ptr) {}

    pub fn gdi_set_transparent_color(&mut self, transparent_color: u8) {
        self.gdi.transparent_color = transparent_color;
    }

    pub fn gdi_disable_z_buffer(&mut self) {
        self.gdi.zbuffer_disabled = true;
    }

    pub fn gdi_enable_z_buffer(&mut self) {
        self.gdi.zbuffer_disabled = false;
    }

    /// `Gdi::remapColorToRenderMode`: identity outside of GdiV1.
    pub fn gdi_remap_color_to_render_mode(&self, col: u8) -> u8 {
        col
    }

    /// `Gdi::setRenderModeColorMap`: nothing outside of GdiV1.
    pub fn gdi_set_render_mode_color_map(&mut self, _map: &[u8]) {}

    // -----------------------------------------------------------------------
    // Virtual Screens
    // -----------------------------------------------------------------------

    pub fn init_screens(&mut self, b: i32, h: i32) {
        // The rtBuffer resources 1..8 the C++ nukes here are the Vecs inside
        // the VirtScreens; init_virt_screen replaces them.
        let adj = 0;

        self.init_virt_screen(K_BANNER_VIRT_SCREEN, 80, self.screen_width, 12, false, false);

        self.init_virt_screen(K_MAIN_VIRT_SCREEN, b + adj, self.screen_width, h - b, true, true);
        self.init_virt_screen(K_TEXT_VIRT_SCREEN, adj, self.screen_width, b, false, false);
        self.init_virt_screen(K_VERB_VIRT_SCREEN, h + adj, self.screen_width, self.screen_height - h - adj, false, false);
        self.screen_b = b as u16;
        self.screen_h = h as u16;

        self.gdi_init();
    }

    pub fn init_virt_screen(&mut self, slot: i32, top: i32, width: i32, height: i32, twobufs: bool, scrollable: bool) {
        assert!(height >= 0);
        assert!(slot >= 0 && slot < 4);

        let vs = &mut self.virtscr[slot as usize];

        vs.number = slot;
        vs.w = width as i16;
        vs.topline = top as u16;
        vs.h = height as i16;
        vs.has_two_buffers = twobufs;
        vs.xstart = 0;
        vs.back_buf = Vec::new();
        vs.pitch = width;

        let mut size = vs.pitch * vs.h as i32;
        if scrollable {
            // Allow enough spaces so that rooms can be up to 4 resp. 8 screens
            // wide. To achieve horizontal scrolling, SCUMM uses a neat trick:
            // only the offset into the screen buffer (xstart) is changed.
            size += vs.pitch * 4;
        }

        vs.pixels = vec![0; size as usize]; // reset background

        if twobufs {
            vs.back_buf = vec![0; size as usize];
        }

        if slot != 3 {
            vs.set_dirty_range(0, height);
        }
    }

    /// Returns the index into `self.virtscr`.
    pub fn find_virt_screen(&self, y: i32) -> Option<usize> {
        if self.force_banner_virt_screen {
            return Some(3);
        }

        for i in 0..3 {
            let vs = &self.virtscr[i];
            if y >= vs.topline as i32 && y < vs.topline as i32 + vs.h as i32 {
                return Some(i);
            }
        }
        None
    }

    /// `markRectAsDirty(virt, left, right, top, bottom, dirtybit = 0)`
    pub fn mark_rect_as_dirty(&mut self, virt: i32, left: i32, right: i32, top: i32, bottom: i32, dirtybit: i32) {
        let mut top = top;
        let mut bottom = bottom;
        let vs_h = self.virtscr[virt as usize].h as i32;
        let vs_xstart = self.virtscr[virt as usize].xstart as i32;
        let mut lp;
        let mut rp;

        if left > right || top > bottom {
            return;
        }
        if top > vs_h || bottom < 0 {
            return;
        }

        if top < 0 {
            top = 0;
        }
        if bottom > vs_h {
            bottom = vs_h;
        }

        if virt == K_MAIN_VIRT_SCREEN && dirtybit != 0 {
            lp = left / 8 + self.screen_start_strip;
            if lp < 0 {
                lp = 0;
            }

            rp = (right + vs_xstart) / 8;
            if rp >= 200 {
                rp = 200;
            }
            while lp <= rp {
                self.set_gfx_usage_bit(lp, dirtybit);
                lp += 1;
            }
        }

        // The following code used to be in the separate method setVirtscreenDirty
        lp = left / 8;
        rp = right / 8;

        if lp >= self.gdi.num_strips || rp < 0 {
            return;
        }
        if lp < 0 {
            lp = 0;
        }
        if rp >= self.gdi.num_strips {
            rp = self.gdi.num_strips - 1;
        }

        let vs = &mut self.virtscr[virt as usize];
        while lp <= rp {
            if top < vs.tdirty[lp as usize] as i32 {
                vs.tdirty[lp as usize] = top as u16;
            }
            if bottom > vs.bdirty[lp as usize] as i32 {
                vs.bdirty[lp as usize] = bottom as u16;
            }
            lp += 1;
        }
    }

    /// `markRectAsDirty(virt, const Common::Rect &rect, dirtybit = 0)`
    pub fn mark_rect_as_dirty_rect(&mut self, virt: i32, rect: Rect, dirtybit: i32) {
        self.mark_rect_as_dirty(virt, rect.left as i32, rect.right as i32, rect.top as i32, rect.bottom as i32, dirtybit);
    }

    /// Update all dirty screen areas. This method blits all of the internal
    /// engine graphics to the actual display, as needed.
    pub fn draw_dirty_screen_parts(&mut self) {
        // Update verbs
        self.update_dirty_screen(K_VERB_VIRT_SCREEN);

        // Update the conversation area (at the top of the screen)
        self.update_dirty_screen(K_TEXT_VIRT_SCREEN);

        // Update game area ("stage")
        if self.camera.last.x != self.camera.cur.x {
            // Camera moved: redraw everything
            let w = self.virtscr[K_MAIN_VIRT_SCREEN as usize].w as i32;
            let h = self.virtscr[K_MAIN_VIRT_SCREEN as usize].h as i32;
            self.draw_strip_to_screen(K_MAIN_VIRT_SCREEN as usize, 0, w, 0, h);
            self.virtscr[K_MAIN_VIRT_SCREEN as usize].set_dirty_range(h, 0);
        } else {
            self.update_dirty_screen(K_MAIN_VIRT_SCREEN);
        }
    }

    /// Blit the dirty data from the given VirtScreen to the display.
    pub fn update_dirty_screen(&mut self, slot: i32) {
        let slot = slot as usize;

        // Do nothing for unused virtual screens
        if self.virtscr[slot].h == 0 {
            return;
        }

        let mut w = 8;
        let mut start = 0;
        let num_strips = self.gdi.num_strips;

        for i in 0..num_strips {
            let iu = i as usize;
            if self.virtscr[slot].bdirty[iu] != 0 {
                let vs = &mut self.virtscr[slot];
                let top = vs.tdirty[iu] as i32;
                let bottom = vs.bdirty[iu] as i32;
                vs.tdirty[iu] = vs.h as u16;
                vs.bdirty[iu] = 0;
                if i != (num_strips - 1) && vs.bdirty[iu + 1] as i32 == bottom && vs.tdirty[iu + 1] as i32 == top {
                    // Simple optimizations: if two or more neighboring strips
                    // form one bigger rectangle, coalesce them.
                    w += 8;
                    continue;
                }
                self.draw_strip_to_screen(slot, start * 8, w, top, bottom);
                w = 8;
            }
            start = i + 1;
        }
    }

    /// Blit the specified rectangle from the given virtual screen (index
    /// into `self.virtscr`) to the display, text surface composited on top.
    /// Note: top and bottom are in *virtual screen* coordinates, while x is
    /// relative to the *real screen*.
    pub fn draw_strip_to_screen(&mut self, vs: usize, x: i32, width: i32, top: i32, bottom: i32) {
        let mut width = width;
        let mut top = top;
        let mut bottom = bottom;
        let vs_h = self.virtscr[vs].h as i32;
        let vs_w = self.virtscr[vs].w as i32;
        let vs_pitch = self.virtscr[vs].pitch;

        // Short-circuit if nothing has to be drawn
        if bottom <= top || top >= vs_h {
            return;
        }

        // Some paranoia checks
        assert!(top >= 0 && bottom <= vs_h);
        assert!(x >= 0 && width <= vs_pitch);
        assert!(!self.text_surface.pixels.is_empty());

        // Perform some clipping
        if width > vs_w - x {
            width = vs_w - x;
        }
        if top < self.screen_top {
            top = self.screen_top;
        }
        if bottom > self.screen_top + self.screen_height {
            bottom = self.screen_top + self.screen_height;
        }

        // Convert the vertical coordinates to real screen coords
        let y = self.virtscr[vs].topline as i32 + top - self.screen_top;
        let height = bottom - top;

        if width <= 0 || height <= 0 {
            return;
        }

        let mut src = self.virtscr[vs].get_pixels(x, top);

        // Compose the text over the game graphics, straight onto the screen
        // (the C++ goes through _compositeBuf and copyRectToScreen).
        let mut text = self.text_surface.get_base_ptr(x, y);
        assert!(0 == (width & 3));

        assert!(y >= 0 && y < 200);
        assert!(y + height <= 200);
        assert!(x < 320 && x + width <= 320);

        let w = width as usize;
        let mut dst = (y * 320 + x) as usize;
        let pixels = &self.virtscr[vs].pixels;
        let text_pixels = &self.text_surface.pixels;
        let text_pitch = self.text_surface.pitch as usize;
        let screen = &mut self.screen;
        for _ in 0..height {
            for i in 0..w {
                let temp = text_pixels[text + i];
                screen[dst + i] = if temp == CHARSET_MASK_TRANSPARENCY { pixels[src + i] } else { temp };
            }
            src += vs_pitch as usize;
            text += text_pitch;
            dst += 320;
        }
    }

    // -----------------------------------------------------------------------
    // Background buffers & charset mask
    // -----------------------------------------------------------------------

    pub fn init_bg_buffers(&mut self, _height: i32) {
        self.gdi.num_z_buffer = 2;
        assert!(self.gdi.num_z_buffer >= 1 && self.gdi.num_z_buffer <= 8);

        let itemsize = (self.room_height + 4) * self.gdi.num_strips;

        let size = itemsize * self.gdi.num_z_buffer;
        self.gdi.mask_buffer = vec![0; size as usize];

        for i in 0..self.gdi.img_buf_offs.len() as i32 {
            if i < self.gdi.num_z_buffer {
                self.gdi.img_buf_offs[i as usize] = i * itemsize;
            } else {
                self.gdi.img_buf_offs[i as usize] = (self.gdi.num_z_buffer - 1) * itemsize;
            }
        }
    }

    /// Redraw background as needed, i.e. the left/right sides if scrolling
    /// took place etc. Note that this only updated the virtual screen, not
    /// the actual display.
    pub fn redraw_bg_areas(&mut self) {
        let mut val = 0;

        // Redraw parts of the background which are marked as dirty.
        if !self.full_redraw && self.bg_needs_redraw {
            let mut i = 0;
            while i != self.gdi.num_strips {
                if self.test_gfx_usage_bit(self.screen_start_strip + i, USAGE_BIT_DIRTY) {
                    self.redraw_bg_strip(i, 1);
                }
                i += 1;
            }
        }

        let diff = self.camera.cur.x as i32 - self.camera.last.x as i32;
        if !self.full_redraw && diff == 8 {
            val = -1;
            // scrollLeft()
            self.redraw_bg_strip(self.gdi.num_strips - 1, 1);
        } else if !self.full_redraw && diff == -8 {
            val = 1;
            // scrollRight()
            self.redraw_bg_strip(0, 1);
        } else if self.full_redraw || diff != 0 {
            self.clear_flashlight();
            self.bg_needs_redraw = false;
            self.redraw_bg_strip(0, self.gdi.num_strips);
        }

        self.draw_room_objects(val);
        self.bg_needs_redraw = false;
    }

    pub fn redraw_bg_strip(&mut self, start: i32, num: i32) {
        let s = self.screen_start_strip + start;

        for i in 0..num {
            self.set_gfx_usage_bit(s + i, USAGE_BIT_DIRTY);
        }

        let room = self.get_resource_address(RT_ROOM, self.room_resource).expect("redrawBGStrip: room not loaded");
        let ptr = Ptr::new(room, self.im00_offs as usize);

        let h = self.virtscr[K_MAIN_VIRT_SCREEN as usize].h as i32;
        self.gdi_draw_bitmap(&ptr, K_MAIN_VIRT_SCREEN as usize, s, 0, self.room_width, h, s, num, 0);
    }

    /// `restoreBackground(rect, backColor = 0)`
    pub fn restore_background(&mut self, rect: Rect, back_color: u8) {
        let mut rect = rect;

        if rect.top < 0 {
            rect.top = 0;
        }
        if rect.left >= rect.right || rect.top >= rect.bottom {
            return;
        }

        let vsi = match self.find_virt_screen(rect.top as i32) {
            Some(v) => v,
            None => return,
        };

        if rect.left > self.virtscr[vsi].w {
            return;
        }

        // Convert 'rect' to local (virtual screen) coordinates
        let topline = self.virtscr[vsi].topline;
        rect.top = (rect.top as i32 - topline as i32) as i16;
        rect.bottom = (rect.bottom as i32 - topline as i32) as i16;

        let clip = Rect::new(0, 0, self.virtscr[vsi].w, self.virtscr[vsi].h);
        rect.clip(&clip);

        let height = rect.height() as i32;
        let width = rect.width() as i32;

        let number = self.virtscr[vsi].number;
        self.mark_rect_as_dirty_rect(number, rect, USAGE_BIT_RESTORED);

        let screen_buf = self.virtscr[vsi].get_pixels(rect.left as i32, rect.top as i32);

        if height == 0 {
            return;
        }

        if self.virtscr[vsi].has_two_buffers && self.current_room != 0 && self.is_light_on() {
            let back = self.virtscr[vsi].get_back_pixels(rect.left as i32, rect.top as i32);
            let vs = &mut self.virtscr[vsi];
            let pitch = vs.pitch;
            blit(&mut vs.pixels, screen_buf, pitch, &vs.back_buf, back, pitch, width, height);
            if number == K_MAIN_VIRT_SCREEN && self.charset.has_mask {
                let mask = self.text_surface.get_base_ptr(rect.left as i32, rect.top as i32 - self.screen_top);
                let pitch = self.text_surface.pitch;
                fill(&mut self.text_surface.pixels, mask, pitch, CHARSET_MASK_TRANSPARENCY as u16, width, height);
            }
        } else {
            let vs = &mut self.virtscr[vsi];
            let pitch = vs.pitch;
            fill(&mut vs.pixels, screen_buf, pitch, back_color as u16, width, height);
        }
    }

    pub fn restore_charset_bg(&mut self) {
        self.next_left = self.string[0].xpos as i32;
        self.next_top = self.string[0].ypos as i32 + self.screen_top;

        if self.charset.has_mask || self.post_gui_char_mask {
            self.post_gui_char_mask = false;
            self.charset.has_mask = false;
            self.charset.str.left = -1;
            self.charset.left = -1;

            // Restore background on the whole text area. This code is based on
            // restoreBackground(), but was changed to only restore those parts which are
            // currently covered by the charset mask.

            let vsi = self.charset.text_screen_id as usize;
            if self.virtscr[vsi].h == 0 {
                return;
            }

            let number = self.virtscr[vsi].number;
            let (w, h) = (self.virtscr[vsi].w as i32, self.virtscr[vsi].h as i32);
            self.mark_rect_as_dirty(number, 0, w, 0, h, USAGE_BIT_RESTORED);

            let screen_buf = self.virtscr[vsi].get_pixels(0, 0);

            if self.virtscr[vsi].has_two_buffers && self.current_room != 0 && self.is_light_on() {
                if number != K_MAIN_VIRT_SCREEN {
                    // Restore from back buffer
                    let back = self.virtscr[vsi].get_back_pixels(0, 0);
                    let vs = &mut self.virtscr[vsi];
                    let pitch = vs.pitch;
                    blit(&mut vs.pixels, screen_buf, pitch, &vs.back_buf, back, pitch, w, h);
                }
            } else if !(self.message_banner_active && (self.get_current_lights() & LIGHTMODE_FLASHLIGHT_ON) != 0) {
                // Clear area
                let vs = &mut self.virtscr[vsi];
                let n = (vs.h as i32 * vs.pitch) as usize;
                vs.pixels[screen_buf..screen_buf + n].fill(0);
            }

            if self.virtscr[vsi].has_two_buffers {
                // Clean out the charset mask
                self.clear_text_surface();
            }
        }
    }

    pub fn clear_charset_mask(&mut self) {
        let n = self.gdi.img_buf_offs[1] as usize;
        self.gdi.mask_buffer[..n].fill(0);
    }

    pub fn clear_text_surface(&mut self) {
        let pitch = self.text_surface.pitch;
        let (w, h) = (self.text_surface.w as i32, self.text_surface.h as i32);
        fill(&mut self.text_surface.pixels, 0, pitch, CHARSET_MASK_TRANSPARENCY as u16, w, h);
    }

    /// Offset into `self.gdi.mask_buffer` (negative when y is).
    pub fn get_mask_buffer(&self, x: i32, y: i32, z: i32) -> i32 {
        let xstart = self.virtscr[K_MAIN_VIRT_SCREEN as usize].xstart as i32;
        self.gdi_get_mask_buffer((x + xstart) / 8, y, z)
    }

    /// Offset into `self.gdi.mask_buffer` (negative when y is).
    pub fn gdi_get_mask_buffer(&self, x: i32, y: i32, z: i32) -> i32 {
        x + y * self.gdi.num_strips + self.gdi.img_buf_offs[z as usize]
    }

    // -----------------------------------------------------------------------
    // Misc
    // -----------------------------------------------------------------------

    pub fn draw_box(&mut self, x: i32, y: i32, x2: i32, y2: i32, color: i32) {
        let (mut x, mut y, mut x2, mut y2) = (x, y, x2, y2);

        let vsi = match self.find_virt_screen(y) {
            Some(v) => v,
            None => return,
        };

        if x > x2 {
            std::mem::swap(&mut x, &mut x2);
        }

        if y > y2 {
            std::mem::swap(&mut y, &mut y2);
        }

        x2 += 1;
        y2 += 1;

        let vs_w = self.virtscr[vsi].w as i32;
        let vs_h = self.virtscr[vsi].h as i32;
        let number = self.virtscr[vsi].number;

        // Adjust for the topline of the VirtScreen
        y -= self.virtscr[vsi].topline as i32;
        y2 -= self.virtscr[vsi].topline as i32;

        // Clip the coordinates
        if x < 0 {
            x = 0;
        } else if x >= vs_w {
            return;
        }

        if x2 < 0 {
            return;
        } else if x2 > vs_w {
            x2 = vs_w;
        }

        if y < 0 {
            y = 0;
        } else if y > vs_h {
            return;
        }

        if y2 < 0 {
            return;
        } else if y2 > vs_h {
            y2 = vs_h;
        }

        let width = x2 - x;
        let height = y2 - y;

        if width <= 0 || height <= 0 {
            return;
        }

        self.mark_rect_as_dirty(number, x, x2, y, y2, 0);

        let backbuff = self.virtscr[vsi].get_pixels(x, y);
        let bgbuff = self.virtscr[vsi].get_back_pixels(x, y);

        if color == -1 {
            if number != K_MAIN_VIRT_SCREEN {
                panic!("can only copy bg to main window");
            }

            let vs = &mut self.virtscr[vsi];
            let pitch = vs.pitch;
            blit(&mut vs.pixels, backbuff, pitch, &vs.back_buf, bgbuff, pitch, width, height);
            if self.charset.has_mask {
                let mask = self.text_surface.get_base_ptr(x, y - self.screen_top);
                let pitch = self.text_surface.pitch;
                fill(&mut self.text_surface.pixels, mask, pitch, CHARSET_MASK_TRANSPARENCY as u16, width, height);
            }
        } else {
            let vs = &mut self.virtscr[vsi];
            let pitch = vs.pitch;
            fill(&mut vs.pixels, backbuff, pitch, color as u16, width, height);
        }
    }

    pub fn clear_flashlight(&mut self) {
        self.flashlight.erase_flag = false;
        self.flashlight.buffer = None;
    }

    pub fn draw_flashlight(&mut self) {
        let main = K_MAIN_VIRT_SCREEN as usize;
        let black_color: u16 = 0x00;
        let pitch = self.virtscr[main].pitch;

        // Remove the flash light first if it was previously drawn
        if self.flashlight.erase_flag {
            if let Some(buffer) = self.flashlight.buffer {
                let (w, h) = (self.flashlight.w, self.flashlight.h);
                fill(&mut self.virtscr[main].pixels, buffer, pitch, black_color, w, h);
            }

            let fl = self.flashlight;
            self.mark_rect_as_dirty(K_MAIN_VIRT_SCREEN, fl.x, fl.x + fl.w, fl.y, fl.y + fl.h, USAGE_BIT_DIRTY);

            self.flashlight.erase_flag = false;
        }

        if self.flashlight.x_strips == 0 || self.flashlight.y_strips == 0 {
            return;
        }

        // Calculate the position of the flashlight.
        let mut x = self.mouse.x as i32 + self.virtscr[main].xstart as i32;
        let mut y = self.mouse.y as i32 - self.virtscr[main].topline as i32;

        // The original only shows the flashlight in locations whose:
        // - X position is a multiple of 8;
        // - Y position is a multiple of 2.
        x &= !7;
        y &= !1;

        let vs_h = self.virtscr[main].h as i32;
        let num_strips = self.gdi.num_strips;

        self.flashlight.w = self.flashlight.x_strips as i32 * 8;
        self.flashlight.h = self.flashlight.y_strips as i32 * 8;
        self.flashlight.x = x - self.flashlight.w / 2 - self.screen_start_strip * 8;
        self.flashlight.y = y - self.flashlight.h / 2;

        // Clip the flashlight at the borders
        if self.flashlight.x < 0 {
            self.flashlight.x = 0;
        } else if self.flashlight.x + self.flashlight.w > num_strips * 8 {
            self.flashlight.x = num_strips * 8 - self.flashlight.w;
        }
        if self.flashlight.y < 0 {
            self.flashlight.y = 0;
        } else if self.flashlight.y + self.flashlight.h > vs_h {
            self.flashlight.y = vs_h - self.flashlight.h;
        }

        // Redraw any actors "under" the flashlight
        let mut i = self.flashlight.x / 8;
        while i < (self.flashlight.x + self.flashlight.w) / 8 {
            assert!(0 <= i && i < num_strips);
            self.set_gfx_usage_bit(self.screen_start_strip + i, USAGE_BIT_DIRTY);
            self.virtscr[main].tdirty[i as usize] = 0;
            self.virtscr[main].bdirty[i as usize] = vs_h as u16;
            i += 1;
        }

        let buffer = self.virtscr[main].get_pixels(self.flashlight.x, self.flashlight.y);
        self.flashlight.buffer = Some(buffer);
        let bgbak = self.virtscr[main].get_back_pixels(self.flashlight.x, self.flashlight.y);

        {
            let (w, h) = (self.flashlight.w, self.flashlight.h);
            let vs = &mut self.virtscr[main];
            blit(&mut vs.pixels, buffer, pitch, &vs.back_buf, bgbak, pitch, w, h);
        }

        // Round the corners. Different versions have different rounding parameters.
        {
            let mut height = self.flashlight.h - 1;
            let mut buff_ptr = buffer;
            let fwd = &V2_FWD_CURVE_DATA;
            let bkwd = &V2_BKWD_CURVE_DATA;
            let width = (self.flashlight.w - 8) as usize;
            let px = &mut self.virtscr[main].pixels;

            let mut curve_horiz_line = 0usize;
            for _ in 0..8 {
                let height_loc = (pitch * height) as usize;

                // v1 and v2 use a nibble mask on an half resolution buffer! ARGH!
                // We have to double the maskings in order to match the original,
                // without handling an half-res flashlight buffer...
                let mut pt = 0usize;
                let mut j = 0usize;
                while j < 8 {
                    let f = fwd[pt + curve_horiz_line];
                    let b = bkwd[pt + curve_horiz_line];
                    let f_hi: u8 = if f & 0xF0 != 0 { 0xFF } else { 0x00 };
                    let f_lo: u8 = if f & 0x0F != 0 { 0xFF } else { 0x00 };
                    let b_hi: u8 = if b & 0xF0 != 0 { 0xFF } else { 0x00 };
                    let b_lo: u8 = if b & 0x0F != 0 { 0xFF } else { 0x00 };

                    // Top left
                    px[buff_ptr + j] &= f_hi;
                    px[buff_ptr + j + 1] &= f_lo;

                    // Bottom left
                    px[buff_ptr + j + height_loc] &= f_hi;
                    px[buff_ptr + j + height_loc + 1] &= f_lo;

                    // Top right
                    px[buff_ptr + j + width] &= b_lo;
                    px[buff_ptr + j + width + 1] &= b_hi;

                    // Bottom right
                    px[buff_ptr + j + width + height_loc] &= b_lo;
                    px[buff_ptr + j + width + height_loc + 1] &= b_hi;

                    j += 2;
                    pt += 1;
                }

                height -= 2;
                buff_ptr += pitch as usize;
                curve_horiz_line += 4;
            }
        }

        // Not in the original, but this avoids glitches on the borders of the flashlight, since
        // otherwise the next rects refresh would have been on the next drawFlashlight() call...
        let fl = self.flashlight;
        self.mark_rect_as_dirty(K_MAIN_VIRT_SCREEN, fl.x, fl.x + fl.w, fl.y, fl.y + fl.h, USAGE_BIT_DIRTY);

        self.flashlight.erase_flag = true;
    }

    pub fn get_current_lights(&self) -> i32 {
        self.gfx_var(self.var_current_lights)
    }

    pub fn is_light_on(&self) -> bool {
        (self.get_current_lights() & LIGHTMODE_ROOM_LIGHTS_ON) != 0
    }

    pub fn set_shake(&mut self, mode: i32) {
        if self.shake_enabled != (mode != 0) {
            self.full_redraw = true;
        }

        self.shake_enabled = mode != 0;
        self.shake_frame = 0;
        // _system->setShakePos(0, 0): there is no shake offset here.
    }

    // -----------------------------------------------------------------------
    // Image drawing
    // -----------------------------------------------------------------------

    /// `GdiV2::prepareDrawBitmap`. `vs` is an index into `self.virtscr`.
    ///
    /// Since V3, all graphics data was encoded in strips, which is very efficient
    /// for redrawing only parts of the screen. However, V2 is different: here
    /// the whole graphics are encoded as one big chunk. That makes it rather
    /// difficult to draw only parts of a room/object. We handle the V2 graphics
    /// differently from all other (newer) graphic formats for this reason.
    pub fn gdi_prepare_draw_bitmap(&mut self, ptr: &Ptr, vs: usize, x: i32, y: i32, width: i32, height: i32, stripnr: i32, numstrip: i32) {
        let use_table = !self.gdi.object_mode && self.gdi.room_strips.is_some();
        let left = stripnr * 8;
        let right = left + (numstrip * 8);
        let mut color: u8;
        let mut data: u8 = 0;
        let mut run: i32;
        let mut dither = false;
        let mut dither_table = [0u8; 128];
        let mut the_x: i32;
        let mut the_y: i32;
        let max_x: i32;
        let mut src: usize;

        let pitch = self.virtscr[vs].pitch;
        let two_bufs = self.virtscr[vs].has_two_buffers;
        // In both cases the destination is at buffer position (x * 8, y).
        let mut dst = (y * pitch + x * 8) as isize;

        let mut mask_ptr = self.gdi_get_mask_buffer(x, y, 1) as isize;
        let num_strips = self.gdi.num_strips as isize;
        let vert_strip_next_inc = self.gdi.vert_strip_next_inc as isize;

        if use_table {
            let table = self.gdi.room_strips.as_ref().unwrap();
            run = table.run[stripnr as usize];
            color = table.color[stripnr as usize] as u8;
            src = table.offsets[stripnr as usize] as usize;
            the_x = left;
            max_x = right;
        } else {
            run = 1;
            color = 0;
            src = 0;
            the_x = 0;
            max_x = width;
        }

        // Decode and draw the image data.
        assert!(height <= 128);
        {
            let room_palette = &self.room_palette;
            let vscr = &mut self.virtscr[vs];
            let dst_buf: &mut Vec<u8> = if two_bufs { &mut vscr.back_buf } else { &mut vscr.pixels };
            while the_x < max_x {
                let mut ptr_dither_table = 0usize;
                the_y = 0;
                while the_y < height {
                    run -= 1;
                    if run == 0 {
                        data = ptr.at(src);
                        src += 1;
                        if data & 0x80 != 0 {
                            run = (data & 0x7f) as i32;
                            dither = true;
                        } else {
                            run = (data >> 4) as i32;
                            dither = false;
                        }
                        color = room_palette[(data & 0x0f) as usize];
                        if run == 0 {
                            run = ptr.at(src) as i32;
                            src += 1;
                        }
                    }
                    if !dither {
                        dither_table[ptr_dither_table] = color;
                    }
                    if left <= the_x && the_x < right {
                        // A write past the buffer is memory corruption in the
                        // C++; here it is dropped.
                        if dst >= 0 {
                            if let Some(p) = dst_buf.get_mut(dst as usize) {
                                *p = dither_table[ptr_dither_table];
                            }
                        }
                        ptr_dither_table += 1;
                        dst += pitch as isize;
                    }
                    the_y += 1;
                }
                if left <= the_x && the_x < right {
                    dst -= vert_strip_next_inc;
                }
                the_x += 1;
            }
        }

        // Draw mask (zplane) data
        the_y = 0;

        if use_table {
            let table = self.gdi.room_strips.as_ref().unwrap();
            src = table.zoffsets[stripnr as usize] as usize;
            run = table.zrun[stripnr as usize];
            the_x = left;
        } else {
            run = ptr.at(src) as i32;
            src += 1;
            the_x = 0;
        }
        let mask_buf = &mut self.gdi.mask_buffer;
        let src_len = ptr.rest().len();
        while the_x < right {
            let run_flag = run & 0x80;
            if run_flag != 0 {
                run &= 0x7f;
                data = ptr.at(src);
                src += 1;
            }
            loop {
                if run_flag == 0 {
                    data = ptr.at(src);
                    src += 1;
                }

                if left <= the_x {
                    if mask_ptr >= 0 {
                        if let Some(p) = mask_buf.get_mut(mask_ptr as usize) {
                            *p = data;
                        }
                    }
                    mask_ptr += num_strips;
                }
                the_y += 1;
                if the_y >= height {
                    if left <= the_x {
                        mask_ptr -= num_strips * height as isize - 1;
                    }
                    the_y = 0;
                    the_x += 8;
                    if the_x >= right {
                        break;
                    }
                }
                run = run.wrapping_sub(1);
                if run == 0 {
                    break;
                }
                // A zero run length makes the C++ count down through all of
                // int; it only gets there by reading past the resource.
                if run < 0 && src > src_len + 0x10000 {
                    panic!("Gdi::prepareDrawBitmap: mask data runs past the end of the resource");
                }
            }
            run = ptr.at(src) as i32;
            src += 1;
        }
    }

    /// Draw a bitmap onto a virtual screen (`vs`: index into `self.virtscr`).
    /// This is main drawing method for room backgrounds and objects.
    pub fn gdi_draw_bitmap(&mut self, ptr: &Ptr, vs: usize, x: i32, y: i32, width: i32, height: i32, stripnr: i32, numstrip: i32, flag: u8) {
        assert!(height > 0);

        let mut x = x;
        let mut stripnr = stripnr;
        let mut numstrip = numstrip;

        // Check whether lights are turned on or not
        let lights_on = self.is_light_on();

        // getZPlanes: the z-plane list is not used by GdiV2::decodeMask.

        let pitch = self.virtscr[vs].pitch;

        self.gdi.vert_strip_next_inc = (height * pitch - 1) as u32;

        self.gdi.object_mode = (flag & DB_OBJECT_MODE) == DB_OBJECT_MODE;
        self.gdi_prepare_draw_bitmap(ptr, vs, x, y, width, height, stripnr, numstrip);

        let mut sx = x - self.virtscr[vs].xstart as i32 / 8;
        if sx < 0 {
            numstrip -= -sx;
            x += -sx;
            stripnr += -sx;
            sx = 0;
        }

        // Compute the number of strips we have to iterate over.
        let mut limit = self.room_width.max(self.virtscr[vs].w as i32) / 8 - x;
        if limit > numstrip {
            limit = numstrip;
        }
        if limit > self.gdi.num_strips - sx {
            limit = self.gdi.num_strips - sx;
        }
        let vscr = &mut self.virtscr[vs];
        let mut k = 0;
        while k < limit {
            if y < vscr.tdirty[sx as usize] as i32 {
                vscr.tdirty[sx as usize] = y as u16;
            }

            if y + height > vscr.bdirty[sx as usize] as i32 {
                vscr.bdirty[sx as usize] = (y + height) as u16;
            }

            // GdiV2::drawStrip does nothing: drawing was already handled.

            if vscr.has_two_buffers {
                let off = vscr.get_base_ptr(x * 8, y);
                if lights_on {
                    copy8_col(&mut vscr.pixels, off, pitch, &vscr.back_buf, off, height);
                } else {
                    clear8_col(&mut vscr.pixels, off, pitch, height);
                }
            }

            // GdiV2::decodeMask does nothing: zplane was already handled.

            k += 1;
            stripnr += 1;
            sx += 1;
            x += 1;
        }
        let _ = stripnr;
    }

    /// `GdiV2::drawStrip`: nothing, drawing was already handled.
    pub fn gdi_draw_strip(&mut self, _dst_ptr: usize, _vs: usize, _x: i32, _y: i32, _width: i32, _height: i32, _stripnr: i32, _smap_ptr: &Ptr) -> bool {
        false
    }

    /// Reset the background behind an actor or blast object.
    pub fn gdi_reset_background(&mut self, top: i32, bottom: i32, strip: i32) {
        let mut top = top;
        let mut bottom = bottom;
        let lights_on = self.is_light_on();
        let num_strips = self.gdi.num_strips;
        let vs = &mut self.virtscr[K_MAIN_VIRT_SCREEN as usize];

        if top < 0 {
            top = 0;
        }

        if bottom > vs.h as i32 {
            bottom = vs.h as i32;
        }

        if top >= bottom {
            return;
        }

        assert!(0 <= strip && strip < num_strips);

        if top < vs.tdirty[strip as usize] as i32 {
            vs.tdirty[strip as usize] = top as u16;
        }

        if bottom > vs.bdirty[strip as usize] as i32 {
            vs.bdirty[strip as usize] = bottom as u16;
        }

        let off = (top * vs.pitch + (strip + vs.xstart as i32 / 8) * 8) as usize;

        let num_lines_to_process = bottom - top;
        if num_lines_to_process != 0 {
            let pitch = vs.pitch;
            if lights_on {
                copy8_col(&mut vs.pixels, off, pitch, &vs.back_buf, off, num_lines_to_process);
            } else {
                clear8_col(&mut vs.pixels, off, pitch, num_lines_to_process);
            }
        }
    }

    /// Create and fill a table with offsets to the graphic and mask strips in
    /// the given V2 EGA bitmap.
    pub fn gdi_generate_strip_table(&self, src: &Ptr, width: i32, height: i32, table: Option<Box<StripTable>>) -> Box<StripTable> {
        // If no strip table was given to use, allocate a new one
        let mut table = table.unwrap_or_else(|| Box::new(StripTable::new()));

        let mut pos: usize = 0;
        let mut color: u8 = 0;
        let mut data: u8 = 0;
        let mut width = width;
        let mut run: u8 = 1;

        // Decode the graphics strips, and memorize the run/color values
        // as well as the byte offset.
        for x in 0..width {
            if (x % 8) == 0 {
                assert!(x / 8 < 160);
                table.run[(x / 8) as usize] = run as i32;
                table.color[(x / 8) as usize] = color as i32;
                table.offsets[(x / 8) as usize] = pos as i32;
            }

            for _y in 0..height {
                run = run.wrapping_sub(1);
                if run == 0 {
                    data = src.at(pos);
                    pos += 1;
                    if data & 0x80 != 0 {
                        run = data & 0x7f;
                    } else {
                        run = data >> 4;
                    }
                    if run == 0 {
                        run = src.at(pos);
                        pos += 1;
                    }
                    color = data & 0x0f;
                }
            }
        }
        let _ = data;

        // The mask data follows immediately after the graphics.
        let mut x: i32 = 0;
        let mut y = height;
        width /= 8;
        let src_len = src.rest().len();

        loop {
            let mut length = src.at(pos) as i32;
            pos += 1;
            let run_flag = length & 0x80;
            if run_flag != 0 {
                length &= 0x7f;
                pos += 1; // data = *src++
            }
            loop {
                if run_flag == 0 {
                    pos += 1; // data = *src++
                }
                if y == height {
                    assert!(x < 120);
                    table.zoffsets[x as usize] = pos as i32 - 1;
                    table.zrun[x as usize] = length | run_flag;
                }
                y -= 1;
                if y == 0 {
                    width -= 1;
                    if width == 0 {
                        return table;
                    }
                    x += 1;
                    y = height;
                }
                length = length.wrapping_sub(1);
                if length == 0 {
                    break;
                }
                // See gdi_prepare_draw_bitmap.
                if length < 0 && pos > src_len + 0x10000 {
                    panic!("GdiV2::generateStripTable: mask data runs past the end of the resource");
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Transition effects
    // -----------------------------------------------------------------------

    pub fn fade_in(&mut self, effect: i32) {
        if self.disable_fade_in_effect {
            // fadeIn() calls can be disabled in TheDig after a SMUSH movie
            // has been played. Like the original interpreter, we introduce
            // an extra flag to handle this.
            self.disable_fade_in_effect = false;
            self.do_effect = false;
            self.screen_effect_flag = true;
            return;
        }
        self.update_palette();

        match effect {
            0 => {
                // seems to do nothing
            }
            1..=6 => {
                // Some of the transition effects won't work properly unless
                // the screen is marked as clean first.
                self.virtscr[K_MAIN_VIRT_SCREEN as usize].set_dirty_range(0, 0);
                self.transition_effect(effect - 1);
            }
            128 => self.dissolve_effect_selector(),
            129 => {}
            130..=133 => self.scroll_effect(133 - effect),
            134 => self.dissolve_effect(1, 1),
            135 => {
                let h = self.virtscr[K_MAIN_VIRT_SCREEN as usize].h as i32;
                self.dissolve_effect(1, h);
            }
            _ => panic!("Unknown screen effect, {}", effect),
        }
        self.screen_effect_flag = true;
    }

    pub fn fade_out(&mut self, effect: i32) {
        let main = K_MAIN_VIRT_SCREEN as usize;
        self.virtscr[main].set_dirty_range(0, 0);
        self.camera.last.x = self.camera.cur.x;

        if self.screen_effect_flag && effect != 0 {
            // Fill screen 0 with black
            {
                let vs = &mut self.virtscr[main];
                let off = vs.get_pixels(0, 0);
                let n = (vs.pitch * vs.h as i32) as usize;
                vs.pixels[off..off + n].fill(0);
            }

            // Fade to black with the specified effect, if any.
            match effect {
                1..=6 => self.transition_effect(effect - 1),
                128 => self.dissolve_effect_selector(),
                129 => {
                    // Just blit screen 0 to the display (i.e. display will be black)
                    let h = self.virtscr[main].h as i32;
                    self.virtscr[main].set_dirty_range(0, h);
                    self.update_dirty_screen(K_MAIN_VIRT_SCREEN);
                }
                134 => self.dissolve_effect(1, 1),
                135 => {
                    let h = self.virtscr[main].h as i32;
                    self.dissolve_effect(1, h);
                }
                _ => panic!("fadeOut: default case {}", effect),
            }
        }

        self.screen_effect_flag = false;
    }

    /// Perform a transition effect. There are four different effects possible:
    /// 0: Iris effect
    /// 1: Box wipe (a black box expands from the upper-left corner to the lower-right corner)
    /// 2: Box wipe (a black box expands from the lower-right corner to the upper-left corner)
    /// 3: Inverse box wipe
    /// All effects operate on 8x8 blocks of the screen. These blocks are updated
    /// in a certain order; the exact order determines how the effect appears to the user.
    pub fn transition_effect(&mut self, a: i32) {
        let mut delta = [0i32; 16]; // Offset applied during each iteration
        let mut tab_2 = [0i32; 16];
        let main = K_MAIN_VIRT_SCREEN as usize;
        let height = (self.virtscr[main].h as i32).min(self.screen_height);
        let effect = &TRANSITION_EFFECTS[a as usize];
        let _ = effect.num_of_iterations; // hardcoded count is for V3+ only

        let delay = if self.var_fade_delay == 0xFF { K_PICTURE_DELAY } else { self.gfx_var(self.var_fade_delay) };

        let num_of_iterations = if a == 0 || a == 4 { (height as f64 / 16.0).ceil() as i32 } else { height / 8 };

        for i in 0..16 {
            delta[i] = effect.delta_table[i] as i32;
            let mut j = effect.strip_table[i] as i32;
            if j == 24 {
                j = height / 8 - 1;
            }
            tab_2[i] = j;
        }

        let bottom = height / 8;
        for _j in 0..num_of_iterations {
            for i in 0..4 {
                let mut l = tab_2[i * 4];
                let mut t = tab_2[i * 4 + 1];
                let r = tab_2[i * 4 + 2];
                let mut b = tab_2[i * 4 + 3];

                if t == b {
                    while l <= r {
                        if l >= 0 && l < self.gdi.num_strips && t < bottom {
                            self.virtscr[main].tdirty[l as usize] = (self.screen_top + t * 8) as u16;
                            self.virtscr[main].bdirty[l as usize] = (self.screen_top + (b + 1) * 8) as u16;
                        }
                        l += 1;
                    }
                } else {
                    if l < 0 || l >= self.gdi.num_strips || b <= t {
                        continue;
                    }
                    if b > bottom {
                        b = bottom;
                    }
                    if t < 0 {
                        t = 0;
                    }
                    self.virtscr[main].tdirty[l as usize] = (self.screen_top + t * 8) as u16;
                    self.virtscr[main].bdirty[l as usize] = (self.screen_top + (b + 1) * 8) as u16;
                }
                self.update_dirty_screen(K_MAIN_VIRT_SCREEN);
            }

            for i in 0..16 {
                tab_2[i] += delta[i];
            }

            // Draw the current state to the screen and wait
            // for the appropriate number of quarter frames
            if self.fast_mode == 0 {
                self.wait_for_timer(delay, true);
            }
        }
    }

    /// Update width*height areas of the screen, in random order, until the whole
    /// screen has been updated. For instance:
    ///
    /// dissolveEffect(1, 1) produces a pixel-by-pixel dissolve
    /// dissolveEffect(8, 8) produces a square-by-square dissolve
    /// dissolveEffect(virtsrc[0].width, 1) produces a line-by-line dissolve
    pub fn dissolve_effect(&mut self, width: i32, height: i32) {
        let main = K_MAIN_VIRT_SCREEN as usize;
        let vs_w = self.virtscr[main].w as i32;
        let vs_h = self.virtscr[main].h as i32;
        let vs_pitch = self.virtscr[main].pitch;
        let mut can_halt = false;
        let is_1x1_pattern = width == 1 && height == 1;

        let mut w = vs_w / width;
        let mut h = vs_h / height;

        // When used correctly, vs->width % width and vs->height % height
        // should both be zero, but just to be safe...

        if vs_w % width != 0 {
            w += 1;
        }

        if vs_h % height != 0 {
            h += 1;
        }

        let mut offsets = vec![0i32; (w * h) as usize];

        // Create a permutation of offsets into the frame buffer

        if width == 1 && height == 1 {
            // Optimized case for pixel-by-pixel dissolve

            for i in 0..vs_w * vs_h {
                offsets[i as usize] = i;
            }

            for i in 1..w * h {
                let j = self.rnd_get_random_number((i - 1) as u32) as usize;
                offsets[i as usize] = offsets[j];
                offsets[j] = i;
            }
        } else {
            let mut i = 0usize;
            let mut x = 0;
            while x < vs_w {
                let mut y = 0;
                while y < vs_h {
                    offsets[i] = y * vs_pitch + x;
                    i += 1;
                    y += height;
                }
                x += width;
            }

            let offsets2 = offsets.clone();

            for i in 1..w * h {
                let j = self.rnd_get_random_number((i - 1) as u32) as usize;
                offsets[i as usize] = offsets[j];
                offsets[j] = offsets2[i as usize];
            }
        }

        let mut blits = 0;
        let blits_to_freeze = h / 8; // The number of blits between which we delay rendering for pattern 1x1
        let blits_before_refresh = (w * h) / (if blits_to_freeze == 0 { 18 } else { blits_to_freeze });

        for i in 0..(w * h) as usize {
            let x = offsets[i] % vs_pitch;
            let mut y = offsets[i] / vs_pitch;

            if width & 3 == 0 {
                self.draw_strip_to_screen(main, x, width, y, y + height);
            } else {
                let src = self.virtscr[main].get_pixels(x, y);
                y += self.virtscr[main].topline as i32;
                copy_rect_to_screen(&mut self.screen, &self.virtscr[main].pixels, src, vs_pitch, x, y, width, height);
            }

            // Test for 1x1 pattern...
            if is_1x1_pattern {
                blits += 1;
                if blits >= blits_before_refresh {
                    can_halt = true;
                }
            }

            // If that is true, then reset the blits var...
            if can_halt {
                blits = 0;
            }

            // Test for NxM pattern...
            can_halt |= !is_1x1_pattern && (offsets[i] < vs_h);

            // Halt rendering for a quarter frame
            if can_halt {
                can_halt = false;
                self.wait_for_timer(1, true);
            }
        }
    }

    /// Only present in v5 and v6; not ported.
    pub fn scroll_effect(&mut self, dir: i32) {
        panic!("scrollEffect({}): not available in this game", dir);
    }

    pub fn dissolve_effect_selector(&mut self) {
        self.dissolve_effect(8, 4);
    }

    pub fn update_screen_shake_effect(&mut self) {
        if !self.shake_enabled {
            if self.shake_frame != 0 {
                self.shake_frame = 0;
            }
            self.shake_next_tick = 0;
            self.shake_tick_counter = 0;
            return;
        }

        let now = self.get_millis();
        if self.shake_next_tick == 0 {
            self.shake_next_tick = now;
        }

        while now >= self.shake_next_tick {
            self.shake_frame = (self.shake_frame + 1) % NUM_SHAKE_POSITIONS;
            // _system->setShakePos(): there is no shake offset here.
            self.shake_tick_counter = (self.shake_tick_counter as f64 + ((1000000.0 / self.shake_timer_rate) * 8.0)) as u32;
            self.shake_next_tick = self.shake_next_tick.wrapping_add(self.shake_tick_counter / 1000);
            self.shake_tick_counter %= 1000;
        }
    }

    // -----------------------------------------------------------------------
    // usage_bits.cpp
    // -----------------------------------------------------------------------

    pub fn set_gfx_usage_bit(&mut self, strip: i32, bit: i32) {
        assert!(strip >= 0 && strip < (self.gfx_usage_bits.len() / 3) as i32);
        assert!(1 <= bit && bit <= 96);
        let bit = bit - 1;
        self.gfx_usage_bits[(3 * strip + bit / 32) as usize] |= 1u32 << (bit % 32);
    }

    pub fn clear_gfx_usage_bit(&mut self, strip: i32, bit: i32) {
        assert!(strip >= 0 && strip < (self.gfx_usage_bits.len() / 3) as i32);
        assert!(1 <= bit && bit <= 96);
        let bit = bit - 1;
        self.gfx_usage_bits[(3 * strip + bit / 32) as usize] &= !(1u32 << (bit % 32));
    }

    pub fn test_gfx_usage_bit(&self, strip: i32, bit: i32) -> bool {
        assert!(strip >= 0 && strip < (self.gfx_usage_bits.len() / 3) as i32);
        assert!(1 <= bit && bit <= 96);
        let bit = bit - 1;
        (self.gfx_usage_bits[(3 * strip + bit / 32) as usize] & (1u32 << (bit % 32))) != 0
    }

    pub fn test_gfx_any_usage_bits(&self, strip: i32) -> bool {
        // Exclude the DIRTY and RESTORED bits from the test
        let bitmask: [u32; 3] = [0xFFFFFFFF, 0xFFFFFFFF, 0x3FFFFFFF];

        assert!(strip >= 0 && strip < (self.gfx_usage_bits.len() / 3) as i32);
        for i in 0..3 {
            if self.gfx_usage_bits[3 * strip as usize + i] & bitmask[i] != 0 {
                return true;
            }
        }

        false
    }

    pub fn test_gfx_object_usage_bits(&self, strip: i32) -> bool {
        // Test whether any of the DIRTY or RESTORED bits is set
        self.test_gfx_usage_bit(strip, USAGE_BIT_DIRTY) || self.test_gfx_usage_bit(strip, USAGE_BIT_RESTORED)
    }

    pub fn test_gfx_other_usage_bits(&self, strip: i32, bit: i32) -> bool {
        // Don't exclude the DIRTY and RESTORED bits from the test
        let mut bitmask: [u32; 3] = [0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF];

        assert!(strip >= 0 && strip < (self.gfx_usage_bits.len() / 3) as i32);
        assert!(1 <= bit && bit <= 96);
        let bit = bit - 1;
        bitmask[(bit / 32) as usize] &= !(1u32 << (bit % 32));

        for i in 0..3 {
            if self.gfx_usage_bits[3 * strip as usize + i] & bitmask[i] != 0 {
                return true;
            }
        }

        false
    }

    // -----------------------------------------------------------------------
    // camera.cpp
    // -----------------------------------------------------------------------

    pub fn set_camera_at_ex(&mut self, at: i32) {
        self.camera.mode = K_NORMAL_CAMERA_MODE;
        self.camera.cur.x = at as i16;
        self.set_camera_at(at, 0);
        self.camera.moving_to_actor = false;
    }

    pub fn set_camera_at(&mut self, pos_x: i32, _pos_y: i32) {
        if self.camera.mode != K_FOLLOW_ACTOR_CAMERA_MODE || (pos_x - self.camera.cur.x as i32).abs() > (self.screen_width / 2) {
            self.camera.cur.x = pos_x as i16;
        }
        self.camera.dest.x = pos_x as i16;

        if self.var_camera_min_x != 0xFF && (self.camera.cur.x as i32) < self.gfx_var(self.var_camera_min_x) {
            self.camera.cur.x = self.gfx_var(self.var_camera_min_x) as i16;
        }

        if self.var_camera_max_x != 0xFF && (self.camera.cur.x as i32) > self.gfx_var(self.var_camera_max_x) {
            self.camera.cur.x = self.gfx_var(self.var_camera_max_x) as i16;
        }

        if self.var_scroll_script != 0xFF && self.gfx_var(self.var_scroll_script) != 0 {
            self.scumm_vars[self.var_camera_pos_x as usize] = self.camera.cur.x as i32;
            let script = self.gfx_var(self.var_scroll_script);
            self.run_script(script, false, false, None, 0);
        }

        // (Removing visible text when the camera moved is for version > 3.)
    }

    /// `setCameraFollows(Actor *a, bool setCamera = false)`; `a` is the actor's index.
    pub fn set_camera_follows(&mut self, a: usize, set_camera: bool) {
        self.camera.mode = K_FOLLOW_ACTOR_CAMERA_MODE;
        self.camera.follows = self.actors[a].number;

        if !self.a_is_in_current_room(a) {
            let room = self.a_get_room(a);
            self.start_scene(room, None, 0);
            self.camera.mode = K_FOLLOW_ACTOR_CAMERA_MODE;
            self.camera.cur.x = self.a_get_pos(a).x;
            self.set_camera_at(self.camera.cur.x as i32, 0);
        }

        let t = self.a_get_pos(a).x as i32 / 8 - self.screen_start_strip;

        if t < self.camera.left_trigger || t > self.camera.right_trigger || set_camera {
            let x = self.a_get_pos(a).x as i32;
            self.set_camera_at(x, 0);
        }

        for i in 1..self.num_actors as usize {
            if self.a_is_in_current_room(i) {
                self.actors[i].need_redraw = true;
            }
        }
        self.run_inventory_script_ex(0);
    }

    pub fn move_camera(&mut self) {
        let pos = self.camera.cur.x as i32;
        let mut a: Option<usize> = None;
        let snap_to_x = self.snap_scroll || (self.var_camera_fast_x != 0xFF && self.gfx_var(self.var_camera_fast_x) != 0);

        self.camera.cur.x = (self.camera.cur.x as i32 & 0xFFF8) as i16;

        if self.var_camera_min_x != 0xFF && (self.camera.cur.x as i32) < self.gfx_var(self.var_camera_min_x) {
            if snap_to_x {
                self.camera.cur.x = self.gfx_var(self.var_camera_min_x) as i16;
            } else {
                self.camera.cur.x = self.camera.cur.x.wrapping_add(8);
            }
            self.camera_moved();
            return;
        }

        if self.var_camera_max_x != 0xFF && (self.camera.cur.x as i32) > self.gfx_var(self.var_camera_max_x) {
            if snap_to_x {
                self.camera.cur.x = self.gfx_var(self.var_camera_max_x) as i16;
            } else {
                self.camera.cur.x = self.camera.cur.x.wrapping_sub(8);
            }
            self.camera_moved();
            return;
        }

        if self.camera.mode == K_FOLLOW_ACTOR_CAMERA_MODE {
            let n = self.camera.follows as usize;
            assert!(n < self.actors.len(), "moveCamera");
            a = Some(n);

            let actorx = self.a_get_pos(n).x as i32;
            let t = actorx / 8 - self.screen_start_strip;

            if t < self.camera.left_trigger || t > self.camera.right_trigger {
                if snap_to_x {
                    if t > 40 - 5 {
                        self.camera.dest.x = (actorx + 80) as i16;
                    }
                    if t < 5 {
                        self.camera.dest.x = (actorx - 80) as i16;
                    }
                } else {
                    self.camera.moving_to_actor = true;
                }
            }
        }

        if self.camera.moving_to_actor {
            let n = self.camera.follows as usize;
            assert!(n < self.actors.len(), "moveCamera(2)");
            a = Some(n);
            self.camera.dest.x = self.a_get_pos(n).x;
        }

        if self.var_camera_min_x != 0xFF && (self.camera.dest.x as i32) < self.gfx_var(self.var_camera_min_x) {
            self.camera.dest.x = self.gfx_var(self.var_camera_min_x) as i16;
        }

        if self.var_camera_max_x != 0xFF && (self.camera.dest.x as i32) > self.gfx_var(self.var_camera_max_x) {
            self.camera.dest.x = self.gfx_var(self.var_camera_max_x) as i16;
        }

        if snap_to_x {
            self.camera.cur.x = self.camera.dest.x;
        } else {
            if self.camera.cur.x < self.camera.dest.x {
                self.camera.cur.x = self.camera.cur.x.wrapping_add(8);
            }
            if self.camera.cur.x > self.camera.dest.x {
                self.camera.cur.x = self.camera.cur.x.wrapping_sub(8);
            }
        }

        // Actor 'a' is set a bit above
        if self.camera.moving_to_actor {
            let n = a.expect("moveCamera: no actor");
            if (self.camera.cur.x as i32 / 8) == (self.a_get_pos(n).x as i32 / 8) {
                self.camera.moving_to_actor = false;
            }
        }

        self.camera_moved();

        if self.var_scroll_script != 0xFF && self.gfx_var(self.var_scroll_script) != 0 && pos != self.camera.cur.x as i32 {
            self.scumm_vars[self.var_camera_pos_x as usize] = self.camera.cur.x as i32;
            let script = self.gfx_var(self.var_scroll_script);
            self.run_script(script, false, false, None, 0);
        }
    }

    pub fn camera_moved(&mut self) {
        if (self.camera.cur.x as i32) < (self.screen_width / 2) {
            self.camera.cur.x = (self.screen_width / 2) as i16;
        } else if (self.camera.cur.x as i32) > self.room_width - (self.screen_width / 2) {
            self.camera.cur.x = (self.room_width - (self.screen_width / 2)) as i16;
        }

        self.screen_start_strip = self.camera.cur.x as i32 / 8 - self.gdi.num_strips / 2;
        self.screen_end_strip = self.screen_start_strip + self.gdi.num_strips - 1;

        self.screen_top = self.camera.cur.y as i32 - (self.screen_height / 2);
        let screen_left = self.screen_start_strip * 8;

        self.virtscr[K_MAIN_VIRT_SCREEN as usize].xstart = screen_left as u16;
    }

    pub fn pan_camera_to(&mut self, x: i32, _y: i32) {
        self.camera.dest.x = x as i16;
        self.camera.mode = K_PANNING_CAMERA_MODE;
        self.camera.moving_to_actor = false;
    }

    pub fn actor_follow_camera(&mut self, act: i32) {
        let old = self.camera.follows;
        assert!(act >= 0 && (act as usize) < self.actors.len(), "actorFollowCamera");
        self.set_camera_follows(act as usize, false);
        if self.camera.follows != old {
            self.run_inventory_script_ex(0);
        }

        self.camera.moving_to_actor = false;
    }

    // -----------------------------------------------------------------------
    // palette.cpp
    // -----------------------------------------------------------------------

    /// `resetPalette(bool isBootUp = false)`
    pub fn reset_palette(&mut self, is_boot_up: bool) {
        self.set_palette_from_table(&TABLE_EGA_PALETTE, (TABLE_EGA_PALETTE.len() / 3) as i32, 0);
        self.set_dirty_colors(0, 255);

        if is_boot_up {
            self.update_palette();
        }
    }

    /// `setPaletteFromTable(ptr, numcolor, firstIndex = 0)`
    pub fn set_palette_from_table(&mut self, ptr: &[u8], numcolor: i32, index: i32) {
        let mut index = index;
        let mut p = 0usize;
        let mut numcolor = numcolor;
        while numcolor > 0 {
            self.set_pal_color(index, ptr[p] as i32, ptr[p + 1] as i32, ptr[p + 2] as i32);
            numcolor -= 1;
            index += 1;
            p += 3;
        }
    }

    pub fn set_dirty_colors(&mut self, min: i32, max: i32) {
        if self.pal_dirty_min > min {
            self.pal_dirty_min = min;
        }
        if self.pal_dirty_max < max {
            self.pal_dirty_max = max;
        }

        self.palette_changed_counter = self.palette_changed_counter.wrapping_add(1); // HE99+
    }

    /// Nothing ever starts a palette manipulation in this game
    /// (`_palManipPalette` stays null).
    pub fn pal_manipulate(&mut self) {}

    pub fn swap_pal_colors(&mut self, a: i32, b: i32) {
        if a as u32 >= 256 || b as u32 >= 256 {
            panic!("swapPalColors: invalid values, {}, {}", a, b);
        }

        let (ap, bp) = ((a * 3) as usize, (b * 3) as usize);
        for i in 0..3 {
            self.current_palette.swap(ap + i, bp + i);
        }

        self.set_dirty_colors(a, a);
        self.set_dirty_colors(b, b);
    }

    pub fn copy_pal_color(&mut self, dst: i32, src: i32) {
        if dst as u32 >= 256 || src as u32 >= 256 {
            panic!("copyPalColor: invalid values, {}, {}", dst, src);
        }

        let (dp, sp) = ((dst * 3) as usize, (src * 3) as usize);
        for i in 0..3 {
            self.current_palette[dp + i] = self.current_palette[sp + i];
        }

        self.set_dirty_colors(dst, dst);
    }

    pub fn set_pal_color(&mut self, idx: i32, r: i32, g: i32, b: i32) {
        self.current_palette[(idx * 3) as usize] = r as u8;
        self.current_palette[(idx * 3 + 1) as usize] = g as u8;
        self.current_palette[(idx * 3 + 2) as usize] = b as u8;

        self.set_dirty_colors(idx, idx);
    }

    /// Hands the dirty colours to the "system": `self.system_palette`.
    pub fn update_palette(&mut self) {
        if self.pal_dirty_max == -1 {
            return;
        }

        let first = self.pal_dirty_min;
        let num = self.pal_dirty_max - first + 1;

        // _shadowPalRemap is false for v2.
        let mut i = self.pal_dirty_min;
        while i <= self.pal_dirty_max {
            let p = (i * 3) as usize;
            self.system_palette[p] = self.current_palette[p];
            self.system_palette[p + 1] = self.current_palette[p + 1];
            self.system_palette[p + 2] = self.current_palette[p + 2];
            i += 1;
        }
        let _ = num;

        self.pal_dirty_max = -1;
        self.pal_dirty_min = 256;

        self.system_palette_dirty = true;
    }
}
