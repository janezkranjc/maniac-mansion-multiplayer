//! Port of ScummVM's `costume.cpp` / `base-costume.cpp` (and their headers)
//! as Maniac Mansion v2 DOS reaches them: `ClassicCostumeLoader`,
//! `ClassicCostumeRenderer` and `BaseCostumeRenderer`.
//!
//! This program is free software: you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the
//! Free Software Foundation, either version 3 of the License, or (at your
//! option) any later version.

use crate::*;

const K_MAIN_VIRT_SCREEN: i32 = 0;
const LIGHTMODE_ACTOR_USE_COLORS: i32 = 1 << 3;

/// `smallCostumeScaleTable`
pub const SMALL_COSTUME_SCALE_TABLE: [u8; 256] = [
    0xFF, 0xFD, 0x7D, 0xBD, 0x3D, 0xDD, 0x5D, 0x9D,
    0x1D, 0xED, 0x6D, 0xAD, 0x2D, 0xCD, 0x4D, 0x8D,
    0x0D, 0xF5, 0x75, 0xB5, 0x35, 0xD5, 0x55, 0x95,
    0x15, 0xE5, 0x65, 0xA5, 0x25, 0xC5, 0x45, 0x85,
    0x05, 0xF9, 0x79, 0xB9, 0x39, 0xD9, 0x59, 0x99,
    0x19, 0xE9, 0x69, 0xA9, 0x29, 0xC9, 0x49, 0x89,
    0x09, 0xF1, 0x71, 0xB1, 0x31, 0xD1, 0x51, 0x91,
    0x11, 0xE1, 0x61, 0xA1, 0x21, 0xC1, 0x41, 0x81,
    0x01, 0xFB, 0x7B, 0xBB, 0x3B, 0xDB, 0x5B, 0x9B,
    0x1B, 0xEB, 0x6B, 0xAB, 0x2B, 0xCB, 0x4B, 0x8B,
    0x0B, 0xF3, 0x73, 0xB3, 0x33, 0xD3, 0x53, 0x93,
    0x13, 0xE3, 0x63, 0xA3, 0x23, 0xC3, 0x43, 0x83,
    0x03, 0xF7, 0x77, 0xB7, 0x37, 0xD7, 0x57, 0x97,
    0x17, 0xE7, 0x67, 0xA7, 0x27, 0xC7, 0x47, 0x87,
    0x07, 0xEF, 0x6F, 0xAF, 0x2F, 0xCF, 0x4F, 0x8F,
    0x0F, 0xDF, 0x5F, 0x9F, 0x1F, 0xBF, 0x3F, 0x7F,
    0x00, 0x80, 0x40, 0xC0, 0x20, 0xA0, 0x60, 0xE0,
    0x10, 0x90, 0x50, 0xD0, 0x30, 0xB0, 0x70, 0xF0,
    0x08, 0x88, 0x48, 0xC8, 0x28, 0xA8, 0x68, 0xE8,
    0x18, 0x98, 0x58, 0xD8, 0x38, 0xB8, 0x78, 0xF8,
    0x04, 0x84, 0x44, 0xC4, 0x24, 0xA4, 0x64, 0xE4,
    0x14, 0x94, 0x54, 0xD4, 0x34, 0xB4, 0x74, 0xF4,
    0x0C, 0x8C, 0x4C, 0xCC, 0x2C, 0xAC, 0x6C, 0xEC,
    0x1C, 0x9C, 0x5C, 0xDC, 0x3C, 0xBC, 0x7C, 0xFC,
    0x02, 0x82, 0x42, 0xC2, 0x22, 0xA2, 0x62, 0xE2,
    0x12, 0x92, 0x52, 0xD2, 0x32, 0xB2, 0x72, 0xF2,
    0x0A, 0x8A, 0x4A, 0xCA, 0x2A, 0xAA, 0x6A, 0xEA,
    0x1A, 0x9A, 0x5A, 0xDA, 0x3A, 0xBA, 0x7A, 0xFA,
    0x06, 0x86, 0x46, 0xC6, 0x26, 0xA6, 0x66, 0xE6,
    0x16, 0x96, 0x56, 0xD6, 0x36, 0xB6, 0x76, 0xF6,
    0x0E, 0x8E, 0x4E, 0xCE, 0x2E, 0xAE, 0x6E, 0xEE,
    0x1E, 0x9E, 0x5E, 0xDE, 0x3E, 0xBE, 0x7E, 0xFE,
];

/// `CostumeInfo`: the 12 byte header in front of every cel (little endian
/// in the resource).
#[derive(Clone, Copy, Debug, Default)]
pub struct CostumeInfo {
    pub width: u16,
    pub height: u16,
    pub rel_x: i16,
    pub rel_y: i16,
    pub move_x: i16,
    pub move_y: i16,
}

impl CostumeInfo {
    /// Reads the packed struct at `p`.
    pub fn read(p: &Ptr) -> CostumeInfo {
        CostumeInfo {
            width: p.le16(0),
            height: p.le16(2),
            rel_x: p.le16(4) as i16,
            rel_y: p.le16(6) as i16,
            move_x: p.le16(8) as i16,
            move_y: p.le16(10) as i16,
        }
    }
}

/// `ClassicCostumeLoader`. The pointers are `None` until a costume is loaded.
#[derive(Clone, Debug)]
pub struct CostumeLoader {
    pub id: i32,
    pub baseptr: Option<Ptr>,
    pub anim_cmds: Option<Ptr>,
    pub data_offsets: Option<Ptr>,
    pub palette: Option<Ptr>,
    pub frame_offsets: Option<Ptr>,
    pub num_colors: u8,
    pub num_anim: u8,
    pub format: u8,
    pub mirror: bool,
}

impl CostumeLoader {
    pub fn new() -> CostumeLoader {
        CostumeLoader {
            id: -1,
            baseptr: None,
            anim_cmds: None,
            data_offsets: None,
            palette: None,
            frame_offsets: None,
            num_colors: 0,
            num_anim: 0,
            format: 0,
            mirror: false,
        }
    }
}

impl Default for CostumeLoader {
    fn default() -> Self {
        CostumeLoader::new()
    }
}

/// `BaseCostumeRenderer::ByleRLEData`.
///
/// `dest_ptr` is an offset into the destination buffer (see
/// `CostumeOut`), `mask_ptr` an offset into the mask storage (see
/// `cr_get_mask_buffer`); both may be negative, as the C++ pointers may
/// point in front of their buffers before clipping.
#[derive(Clone, Debug)]
pub struct ByleRLEData {
    pub x: i32,
    pub y: i32,
    pub scale_table: &'static [u8; 256],
    pub skip_width: i32,
    pub dest_ptr: isize,
    pub mask_ptr: i32,
    pub scale_x_step: i32,
    pub mask: u8,
    pub shr: u8,
    pub rep_color: u8,
    pub rep_len: u8,
    pub bounds_rect: Rect,
    pub scale_x_index: i32,
    pub scale_y_index: i32,
    pub scale_index_mask: i32,
}

impl ByleRLEData {
    pub fn new() -> ByleRLEData {
        ByleRLEData {
            x: 0,
            y: 0,
            scale_table: &SMALL_COSTUME_SCALE_TABLE,
            skip_width: 0,
            dest_ptr: 0,
            mask_ptr: 0,
            scale_x_step: 0,
            mask: 0,
            shr: 0,
            rep_color: 0,
            rep_len: 0,
            bounds_rect: Rect::default(),
            scale_x_index: 0,
            scale_y_index: 0,
            scale_index_mask: 0,
        }
    }
}

impl Default for ByleRLEData {
    fn default() -> Self {
        ByleRLEData::new()
    }
}

/// `BaseCostumeRenderer::_out` (a `Graphics::Surface` copy of the virtual
/// screen whose pixel pointer was moved): which buffer is drawn into and
/// where its pixel (0, 0) lies.
#[derive(Clone, Copy, Debug, Default)]
pub struct CostumeOut {
    /// Index into `Scumm::virtscr` of the screen drawn into.
    pub vs: usize,
    /// Draw into that screen's `back_buf` instead of its `pixels`.
    pub back_buf: bool,
    /// `_out.getPixels()`: offset of pixel (0, 0) in that buffer.
    pub pixels: isize,
    pub w: i16,
    pub h: i16,
    pub pitch: i32,
}

impl CostumeOut {
    /// `Graphics::Surface::getBasePtr` (one byte per pixel).
    pub fn get_base_ptr(&self, x: i32, y: i32) -> isize {
        self.pixels + y as isize * self.pitch as isize + x as isize
    }
}

/// `ClassicCostumeRenderer` with its `BaseCostumeRenderer` base.
#[derive(Clone, Debug)]
pub struct CostumeRenderer {
    // BaseCostumeRenderer, public
    pub clip_override: Rect,
    pub actor_id: u8,

    pub shadow_mode: u8,
    /// `byte *_shadowTable`; never set for this game (v5+ only).
    pub shadow_table: Option<Vec<u8>>,

    pub actor_x: i32,
    pub actor_y: i32,
    pub zbuf: u8,
    pub scale_x: u8,
    pub scale_y: u8,

    pub draw_top: i32,
    pub draw_bottom: i32,
    pub palette_num: u8,
    pub skip_limbs: bool,
    pub actor_draw_vir_scr: bool,

    // BaseCostumeRenderer, protected
    pub akos_rendering: bool,
    pub out: CostumeOut,
    pub num_strips: i32,
    pub src_ptr: Option<Ptr>,
    pub x_move: i32,
    pub y_move: i32,
    pub draw_actor_to_right: bool,
    pub num_blocks: i32,
    pub width: i32,
    pub height: i32,
    pub palette: [u16; 256],

    // ClassicCostumeRenderer
    pub loaded: CostumeLoader,
}

impl CostumeRenderer {
    pub fn new() -> CostumeRenderer {
        CostumeRenderer {
            clip_override: Rect::default(),
            actor_id: 0,
            shadow_mode: 0,
            shadow_table: None,
            actor_x: 0,
            actor_y: 0,
            zbuf: 0,
            scale_x: 0,
            scale_y: 0,
            draw_top: 0,
            draw_bottom: 0,
            palette_num: 0,
            skip_limbs: false,
            actor_draw_vir_scr: false,
            akos_rendering: false,
            out: CostumeOut::default(),
            num_strips: -1,
            src_ptr: None,
            x_move: 0,
            y_move: 0,
            draw_actor_to_right: false,
            num_blocks: 0,
            width: 0,
            height: 0,
            palette: [0; 256],
            loaded: CostumeLoader::new(),
        }
    }
}

impl Default for CostumeRenderer {
    fn default() -> Self {
        CostumeRenderer::new()
    }
}

/// `p[i]` for a signed index; bytes outside the resource read as 0.
fn ptr_at(p: &Ptr, i: i32) -> u8 {
    let o = p.off as i64 + i as i64;
    if o < 0 {
        0
    } else {
        p.data.get(o as usize).copied().unwrap_or(0)
    }
}

/// `READ_LE_UINT16(p + i)` for a signed index.
fn ptr_le16(p: &Ptr, i: i32) -> u16 {
    ptr_at(p, i) as u16 | (ptr_at(p, i.wrapping_add(1)) as u16) << 8
}

/// `revBitMask(x)`, for `x` in 0..=7.
fn rev_bit_mask(x: i32) -> u8 {
    (0x80u32 >> (x as u32 & 31)) as u8
}

// ---------------------------------------------------------------------------
// ClassicCostumeLoader
// ---------------------------------------------------------------------------

impl Scumm {
    /// The body of `ClassicCostumeLoader::loadCostume`, returning the loader
    /// state instead of storing it: the C++ has two loader objects
    /// (`_costumeLoader` and the renderer's `_loaded`).
    fn cl_load_costume_state(&mut self, id: i32) -> CostumeLoader {
        let data = match self.get_resource_address(RT_COSTUME, id) {
            Some(d) => d,
            None => panic!("Costume {} is not loaded", id),
        };
        // GF_OLD_BUNDLE: `ptr += -2`, so `ptr[n]` is byte `n - 2` of the
        // resource. Offsets below are relative to the resource start.
        let res = Ptr::new(data, 0);

        let num_anim = res.at(4); // ptr[6]
        let format = res.at(5) & 0x7F; // ptr[7]
        let mirror = (res.at(5) & 0x80) != 0;
        let palette = res.add(6); // ptr + 8

        match format {
            0x57 | 0x58 | 0x59 | 0x60 | 0x61 => {}
            _ => panic!("Costume {} with format 0x{:X} is invalid", id, format),
        }

        // In GF_OLD_BUNDLE games, there is no actual palette, just a single
        // color byte, and all offsets are shifted by 2 (`_baseptr += 2`).
        let num_colors: u8 = if format == 0x57 { 0 } else { 1 };
        let mut baseptr: usize = 0; // (ptr) + 2

        let ptr = 6 + num_colors as usize; // ptr += 8 + _numColors
        let frame_offsets = res.add(ptr + 2);
        let data_offsets;
        if format == 0x57 {
            data_offsets = res.add(ptr + 18);
            baseptr += 4;
        } else {
            data_offsets = res.add(ptr + 34);
        }
        let anim_cmds = res.add(baseptr + res.le16(ptr) as usize);

        CostumeLoader {
            id,
            baseptr: Some(res.add(baseptr)),
            anim_cmds: Some(anim_cmds),
            data_offsets: Some(data_offsets),
            palette: Some(palette),
            frame_offsets: Some(frame_offsets),
            num_colors,
            num_anim,
            format,
            mirror,
        }
    }

    /// `ClassicCostumeLoader::loadCostume` (on `_costumeLoader`)
    pub fn cl_load_costume(&mut self, id: i32) {
        self.costume_loader = self.cl_load_costume_state(id);
    }

    /// `BaseCostumeLoader::hasManyDirections`
    pub fn cl_has_many_directions(&mut self, _id: i32) -> bool {
        false
    }

    /// `ClassicCostumeLoader::costumeDecodeData`
    pub fn cl_costume_decode_data(&mut self, a: usize, frame: i32, usemask: u32) {
        let mut usemask = usemask;

        let costume = self.actors[a].costume as i32;
        self.cl_load_costume(costume);

        let anim: i32 = new_dir_to_old_dir(self.a_get_facing(a)).wrapping_add(frame.wrapping_mul(4));
        if anim > self.costume_loader.num_anim as i32 {
            return;
        }

        let baseptr = self.costume_loader.baseptr.clone().expect("costume not loaded");
        let data_offsets = self.costume_loader.data_offsets.clone().expect("costume not loaded");
        let anim_cmds = self.costume_loader.anim_cmds.clone().expect("costume not loaded");

        let r_off = ptr_le16(&data_offsets, anim.wrapping_mul(2));
        if r_off == 0 {
            // r == baseptr
            return;
        }
        // `r` as an index relative to baseptr
        let mut r: i32 = r_off as i32;

        let mut mask: u32 = ptr_le16(&baseptr, r) as u32;
        r += 2;

        let mut i: usize = 0;
        loop {
            if mask & 0x8000 != 0 {
                let mut j: u32 = ptr_at(&baseptr, r) as u32;
                r += 1;
                if j == 0xFF {
                    j = 0xFFFF;
                }

                if usemask & 0x8000 != 0 {
                    if j == 0xFFFF {
                        let cost = &mut self.actors[a].cost;
                        cost.curpos[i] = 0xFFFF;
                        cost.start[i] = 0;
                        cost.frame[i] = anim as u16;
                    } else {
                        let extra: u8 = ptr_at(&baseptr, r);
                        r += 1;
                        let cmd: u8 = ptr_at(&anim_cmds, j as i32);
                        let cost = &mut self.actors[a].cost;
                        if cmd == 0x7A {
                            cost.stopped &= !(1u32 << i) as u16;
                        } else if cmd == 0x79 {
                            cost.stopped |= (1u32 << i) as u16;
                        } else {
                            cost.start[i] = j as u16;
                            cost.curpos[i] = j as u16;
                            cost.end[i] = j.wrapping_add((extra & 0x7F) as u32) as u16;
                            if extra & 0x80 != 0 {
                                cost.curpos[i] |= 0x8000;
                            }
                            cost.frame[i] = anim as u16;
                        }
                    }
                } else if j != 0xFFFF {
                    r += 1;
                }
            }
            i += 1;
            usemask <<= 1;
            mask <<= 1;
            if mask & 0xFFFF == 0 {
                break;
            }
        }
    }

    /// `ClassicCostumeLoader::increaseAnims`
    pub fn cl_increase_anims(&mut self, a: usize) -> bool {
        let mut r = false;

        for i in 0..16 {
            if self.actors[a].cost.curpos[i as usize] != 0xFFFF {
                r |= self.cl_increase_anim(a, i);
            }
        }
        r
    }

    /// `ClassicCostumeLoader::increaseAnim`
    pub fn cl_increase_anim(&mut self, a: usize, slot: i32) -> bool {
        let slot = slot as usize;

        if self.actors[a].cost.curpos[slot] == 0xFFFF {
            return false;
        }

        let anim_cmds = self.costume_loader.anim_cmds.clone().expect("costume not loaded");

        let highflag: i32 = self.actors[a].cost.curpos[slot] as i32 & 0x8000;
        let mut i: i32 = self.actors[a].cost.curpos[slot] as i32 & 0x7FFF;
        let end: i32 = self.actors[a].cost.end[slot] as i32;
        let code: u8 = ptr_at(&anim_cmds, i) & 0x7F;

        // _game.version <= 3
        if ptr_at(&anim_cmds, i) & 0x80 != 0 {
            let cost = &mut self.actors[a].cost;
            cost.sound_counter = cost.sound_counter.wrapping_add(1);
        }

        loop {
            if highflag == 0 {
                let old = i;
                i += 1;
                if old >= end {
                    i = self.actors[a].cost.start[slot] as i32;
                }
            } else if i != end {
                i += 1;
            }
            let nc: u8 = ptr_at(&anim_cmds, i);

            if nc == 0x7C {
                let cost = &mut self.actors[a].cost;
                cost.anim_counter = cost.anim_counter.wrapping_add(1);
                if cost.start[slot] as i32 != end {
                    continue;
                }
            } else if nc == 0x78 {
                let cost = &mut self.actors[a].cost;
                cost.sound_counter = cost.sound_counter.wrapping_add(1);
                if cost.start[slot] as i32 != end {
                    continue;
                }
            }

            self.actors[a].cost.curpos[slot] = (i | highflag) as u16;
            return (ptr_at(&anim_cmds, i) & 0x7F) != code;
        }
    }

    /// `ScummEngine::isCostumeInUse` (base-costume.cpp)
    pub fn is_costume_in_use(&mut self, cost: i32) -> bool {
        if self.room_resource != 0 {
            let mut i: i32 = 1;
            while i < self.num_actors as i32 {
                if self.a_is_in_current_room(i as usize) && self.actors[i as usize].costume as i32 == cost {
                    return true;
                }
                i += 1;
            }
        }

        false
    }
}

// ---------------------------------------------------------------------------
// Destination and mask access. Everything that touches other modules'
// pixel and mask storage goes through these four functions.
// ---------------------------------------------------------------------------

impl Scumm {
    /// `*dst` for a destination offset made by `CostumeOut::get_base_ptr`.
    fn cr_out_read(&self, off: isize) -> u8 {
        if off < 0 {
            return 0;
        }
        let out = &self.costume_renderer.out;
        let vs = &self.virtscr[out.vs];
        let buf = if out.back_buf { &vs.back_buf } else { &vs.pixels };
        buf.get(off as usize).copied().unwrap_or(0)
    }

    /// `*dst = v`
    fn cr_out_write(&mut self, off: isize, v: u8) {
        if off < 0 {
            return;
        }
        let out = self.costume_renderer.out;
        let vs = &mut self.virtscr[out.vs];
        let buf = if out.back_buf { &mut vs.back_buf } else { &mut vs.pixels };
        if let Some(p) = buf.get_mut(off as usize) {
            *p = v;
        }
    }

    /// `ScummEngine::getMaskBuffer(x, y, z)`: the "pointer" is an offset
    /// into the mask storage, which may be negative (`y` can be above the
    /// screen; such bytes are never read).
    fn cr_get_mask_buffer(&mut self, x: i32, y: i32, z: i32) -> i32 {
        let xstart = self.virtscr[K_MAIN_VIRT_SCREEN as usize].xstart as i32;
        self.gdi_get_mask_buffer((x + xstart) / 8, y, z)
    }

    /// `*mask` for an offset derived from `cr_get_mask_buffer`.
    fn cr_mask_read(&self, off: i32) -> u8 {
        if off < 0 {
            return 0;
        }
        self.gdi.mask_buffer.get(off as usize).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// ClassicCostumeRenderer / BaseCostumeRenderer
// ---------------------------------------------------------------------------

impl Scumm {
    /// `ClassicCostumeRenderer::setPalette`. `palette` is the actor's
    /// `_palette` (copy it out of the actor before calling).
    pub fn cr_set_palette(&mut self, palette: &[u16]) {
        if self.costume_renderer.loaded.format == 0x57 {
            for i in 0..13 {
                self.costume_renderer.palette[i] = palette[i];
            }
        } else {
            // GF_OLD_BUNDLE
            if self.get_current_lights() & LIGHTMODE_ACTOR_USE_COLORS != 0 {
                for i in 0..16 {
                    self.costume_renderer.palette[i] = palette[i];
                }
                // _game.version == 2, not CGA/Hercules
                self.costume_renderer.palette[12] = 0x0C;
            } else {
                for i in 0..16 {
                    self.costume_renderer.palette[i] = 8;
                }
                self.costume_renderer.palette[12] = 0;
            }
            let idx = self.costume_renderer.loaded.palette.as_ref().expect("costume not loaded").at(0);
            self.costume_renderer.palette[idx as usize] = self.costume_renderer.palette[0];
        }
    }

    /// `ClassicCostumeRenderer::setFacing`
    pub fn cr_set_facing(&mut self, a: usize) {
        let facing = self.a_get_facing(a);
        self.costume_renderer.draw_actor_to_right =
            new_dir_to_old_dir(facing) != 0 || self.costume_renderer.loaded.mirror;
    }

    /// `ClassicCostumeRenderer::setCostume`
    pub fn cr_set_costume(&mut self, costume: i32, _shadow: i32) {
        self.costume_renderer.loaded = self.cl_load_costume_state(costume);
    }

    /// `BaseCostumeRenderer::drawCostume`. `vs` is the index of the virtual
    /// screen in `self.virtscr`, `a` the actor's index.
    pub fn cr_draw_costume(&mut self, vs: usize, num_strips: i32, a: usize, draw_to_back_buf: bool) -> u8 {
        let mut result: u8 = 0;

        let main_xstart = self.virtscr[K_MAIN_VIRT_SCREEN as usize].xstart as i32;

        // _out = vs; _out.setPixels(vs.getBackPixels(0, 0) / vs.getPixels(0, 0));
        let pitch = self.virtscr[vs].pitch as i32;
        let mut out = CostumeOut {
            vs,
            back_buf: draw_to_back_buf,
            pixels: self.virtscr[vs].xstart as isize,
            w: self.virtscr[vs].w as i16,
            h: self.virtscr[vs].h as i16,
            pitch,
        };

        self.costume_renderer.actor_x += main_xstart & 7;
        out.w = pitch as i16; // _out.pitch / _vm->_bytesPerPixel
        out.pixels -= (main_xstart & 7) as isize;
        self.costume_renderer.out = out;

        self.costume_renderer.num_strips = num_strips;

        // GF_OLD_BUNDLE, version 2
        self.costume_renderer.x_move = -72;
        self.costume_renderer.y_move = -100;

        for i in 0..16 {
            result |= self.cr_draw_limb(a, i);
        }
        result
    }

    /// `ClassicCostumeRenderer::drawLimb`
    pub fn cr_draw_limb(&mut self, a: usize, limb: i32) -> u8 {
        let curpos = self.actors[a].cost.curpos[limb as usize];
        let stopped = self.actors[a].cost.stopped;

        // If the specified limb is stopped or not existing, do nothing.
        if curpos == 0xFFFF || (stopped as i32 & (1 << limb)) != 0 {
            return 0;
        }

        // Determine the position the limb is at
        let i: i32 = curpos as i32 & 0x7FFF;

        let baseptr = self.costume_renderer.loaded.baseptr.clone().expect("costume not loaded");
        let frame_offsets = self.costume_renderer.loaded.frame_offsets.clone().expect("costume not loaded");
        let anim_cmds = self.costume_renderer.loaded.anim_cmds.clone().expect("costume not loaded");

        // Get the frame pointer for that limb
        let frameptr = baseptr.add(ptr_le16(&frame_offsets, limb * 2) as usize);

        // Determine the offset to the costume data for the limb at position i
        let code: i32 = (ptr_at(&anim_cmds, i) & 0x7F) as i32;

        // Code 0x7B indicates a limb for which there is nothing to draw
        if code != 0x7B {
            let src = baseptr.add(ptr_le16(&frameptr, code * 2) as usize);

            let xmove_cur: i32;
            let ymove_cur: i32;

            let cr = &mut self.costume_renderer;
            if cr.loaded.format == 0x57 {
                cr.width = src.at(0) as i32 * 8;
                cr.height = src.at(1) as i32;
                xmove_cur = cr.x_move + (src.at(2) as i8) as i32 * 8;
                ymove_cur = cr.y_move - (src.at(3) as i8) as i32;
                cr.x_move += (src.at(4) as i8) as i32 * 8;
                cr.y_move -= (src.at(5) as i8) as i32;
                cr.src_ptr = Some(src.add(6));
            } else {
                let costume_info = CostumeInfo::read(&src);
                cr.width = costume_info.width as i32;
                cr.height = costume_info.height as i32;
                xmove_cur = cr.x_move + costume_info.rel_x as i32;
                ymove_cur = cr.y_move + costume_info.rel_y as i32;
                cr.x_move += costume_info.move_x as i32;
                cr.y_move -= costume_info.move_y as i32;
                cr.src_ptr = Some(src.add(12));
            }

            let mirror = self.costume_renderer.draw_actor_to_right;

            let result = self.cr_paint_cel_byle_rle(xmove_cur, ymove_cur);

            self.costume_renderer.draw_actor_to_right = mirror;
            return result;
        }

        0
    }

    /// `ClassicCostumeRenderer::paintCelByleRLE` (the old `mainRoutine`)
    pub fn cr_paint_cel_byle_rle(&mut self, x_move_cur: i32, y_move_cur: i32) -> u8 {
        let mut comp_data = ByleRLEData::new();

        let format = self.costume_renderer.loaded.format;
        let c64_cost = format == 0x57;

        match format {
            0x60 | 0x61 => {
                // This format is used e.g. in the Sam&Max intro
                let src = self.costume_renderer.src_ptr.clone().expect("no cel");
                let mut ex1: i32 = src.at(0) as i32;
                let ex2: i32 = src.at(1) as i32;
                let mut new_src = src.add(2);
                if ex1 != 0xFF || ex2 != 0xFF {
                    let frame_offsets =
                        self.costume_renderer.loaded.frame_offsets.clone().expect("costume not loaded");
                    let baseptr = self.costume_renderer.loaded.baseptr.clone().expect("costume not loaded");
                    ex1 = ptr_le16(&frame_offsets, ex1 * 2) as i32;
                    new_src = baseptr.add(ptr_le16(&baseptr, ex1 + ex2 * 2) as usize + 14);
                }
                self.costume_renderer.src_ptr = Some(new_src);
            }
            _ => {}
        }

        comp_data.scale_table = &SMALL_COSTUME_SCALE_TABLE;

        comp_data.x = self.costume_renderer.actor_x;
        comp_data.y = self.costume_renderer.actor_y;

        // It's possible that the scale indexes will overflow and wrap
        // around to zero, so it's important that we use the same
        // method of accessing it both when calculating the size of the
        // scaled costume, and when drawing it. See bug #2729.
        comp_data.scale_index_mask = 0xff;

        let mut decode = true;

        let num_colors = self.costume_renderer.loaded.num_colors as i32;
        let draw_flag = self.cr_paint_cel_byle_rle_common(
            x_move_cur,
            y_move_cur,
            num_colors,
            128,
            false,
            c64_cost,
            &mut comp_data,
            &mut decode,
        );

        if !decode {
            return draw_flag;
        }

        let zbuf = self.costume_renderer.zbuf as i32;
        comp_data.mask_ptr = self.cr_get_mask_buffer(0, comp_data.y, zbuf);

        if c64_cost {
            panic!("Costume format 0x57 (byleRLEDecode_C64) is not part of this port");
        } else {
            self.cr_byle_rle_decode(&mut comp_data);
        }

        draw_flag
    }

    /// `BaseCostumeRenderer::clipBoundsRect`: empty for the classic renderer.
    pub fn cr_clip_bounds_rect(&mut self, _bounds_rect: &mut Rect) {}

    /// `ClassicCostumeRenderer::markAsDirty`
    pub fn cr_mark_as_dirty(&mut self, rect: &Rect, _comp_data: &mut ByleRLEData, _decode: &mut bool) {
        let actor_id = self.costume_renderer.actor_id as i32;
        self.mark_rect_as_dirty(
            K_MAIN_VIRT_SCREEN,
            rect.left as i32,
            rect.right as i32 + 1,
            rect.top as i32,
            rect.bottom as i32,
            actor_id,
        );
    }

    /// `BaseCostumeRenderer::paintCelByleRLECommon`
    #[allow(clippy::too_many_arguments)]
    pub fn cr_paint_cel_byle_rle_common(
        &mut self,
        x_move_cur: i32,
        y_move_cur: i32,
        num_colors: i32,
        scaletable_size: i32,
        ami_or_pc_eng_cost: bool,
        c64_cost: bool,
        comp_data: &mut ByleRLEData,
        decode: &mut bool,
    ) -> u8 {
        let mut x_move_cur = x_move_cur;
        let mut y_move_cur = y_move_cur;

        let mut j: i32;
        let mut lines_to_skip: i32 = 0;
        let mut start_scale_index_x: i32;
        let start_scale_index_y: i32;
        let mut rect = Rect::default();
        let mut step: i32;
        let mut draw_flag: u8 = 1;

        let scale_x = self.costume_renderer.scale_x;
        let scale_y = self.costume_renderer.scale_y;
        let width = self.costume_renderer.width;
        let height = self.costume_renderer.height;
        let draw_actor_to_right = self.costume_renderer.draw_actor_to_right;
        let akos_rendering = self.costume_renderer.akos_rendering;

        // Setup color decoding variables
        if num_colors == 32 {
            comp_data.mask = 7;
            comp_data.shr = 3;
        } else if num_colors == 64 {
            comp_data.mask = 3;
            comp_data.shr = 2;
        } else {
            comp_data.mask = 15;
            comp_data.shr = 4;
        }

        let actor_is_scaled = (scale_x != 0xFF) || (scale_y != 0xFF);

        comp_data.bounds_rect.left = 0;
        comp_data.bounds_rect.top = 0;
        comp_data.bounds_rect.right = self.costume_renderer.out.w;
        comp_data.bounds_rect.bottom = self.costume_renderer.out.h;

        let table = comp_data.scale_table;
        let sim = comp_data.scale_index_mask;

        if actor_is_scaled {
            /* Scale direction */
            comp_data.scale_x_step = -1;
            if x_move_cur < 0 {
                x_move_cur = x_move_cur.wrapping_neg();
                comp_data.scale_x_step = 1;
            }

            if draw_actor_to_right {
                /* Adjust X position */
                j = scaletable_size.wrapping_sub(x_move_cur) & sim;
                start_scale_index_x = j;
                for _ in 0..x_move_cur.max(0) {
                    let t = table[(j & sim) as usize];
                    j = j.wrapping_add(1);
                    if t < scale_x {
                        comp_data.x -= comp_data.scale_x_step;
                    }
                }

                rect.right = comp_data.x as i16;
                rect.left = rect.right;

                j = start_scale_index_x;
                for _ in 0..width.max(0) {
                    if rect.right < 0 {
                        lines_to_skip += 1;
                        start_scale_index_x = j;
                    }
                    let t = table[(j & sim) as usize];
                    j = j.wrapping_add(1);
                    if t < scale_x {
                        rect.right = rect.right.wrapping_add(1);
                    }
                }
            } else {
                /* No mirror */
                /* Adjust X position */
                j = scaletable_size.wrapping_add(x_move_cur) & sim;
                start_scale_index_x = j;
                for _ in 0..x_move_cur.max(0) {
                    let t = table[(j & sim) as usize];
                    j = j.wrapping_sub(1);
                    if t < scale_x {
                        comp_data.x += comp_data.scale_x_step;
                    }
                }

                rect.right = comp_data.x as i16;
                rect.left = rect.right;

                j = start_scale_index_x;
                for _ in 0..width.max(0) {
                    if rect.left >= comp_data.bounds_rect.right {
                        start_scale_index_x = j;
                        lines_to_skip += 1;
                    }
                    let t = table[(j & sim) as usize];
                    j = j.wrapping_sub(1);
                    if t < scale_x {
                        rect.left = rect.left.wrapping_sub(1);
                    }
                }
            }

            if lines_to_skip != 0 {
                lines_to_skip -= 1;
            }

            step = -1;
            if y_move_cur < 0 {
                y_move_cur = y_move_cur.wrapping_neg();
                step = -step;
            }

            j = scaletable_size.wrapping_sub(y_move_cur) & sim;
            start_scale_index_y = j;
            for _ in 0..y_move_cur.max(0) {
                let t = table[(j & sim) as usize];
                j = j.wrapping_add(1);
                if t < scale_y {
                    comp_data.y -= step;
                }
            }

            rect.bottom = comp_data.y as i16;
            rect.top = rect.bottom;

            j = start_scale_index_y;
            for _ in 0..height.max(0) {
                let t = table[(j & sim) as usize];
                j = j.wrapping_add(1);
                if t < scale_y {
                    rect.bottom = rect.bottom.wrapping_add(1);
                }
            }
        } else {
            if !draw_actor_to_right {
                x_move_cur = x_move_cur.wrapping_neg();
            }

            comp_data.x = comp_data.x.wrapping_add(x_move_cur);
            comp_data.y = comp_data.y.wrapping_add(y_move_cur);

            if draw_actor_to_right {
                rect.left = comp_data.x as i16;
                rect.right = comp_data.x.wrapping_add(width) as i16;
            } else {
                rect.left = comp_data.x.wrapping_sub(width) as i16;
                rect.right = comp_data.x as i16;
            }

            rect.top = comp_data.y as i16;
            rect.bottom = (rect.top as i32).wrapping_add(height) as i16;

            start_scale_index_x = scaletable_size;
            start_scale_index_y = scaletable_size;
        }

        comp_data.scale_x_index = start_scale_index_x;
        comp_data.scale_y_index = start_scale_index_y;
        comp_data.skip_width = width;
        comp_data.scale_x_step = if draw_actor_to_right { 1 } else { -1 };

        self.cr_clip_bounds_rect(&mut comp_data.bounds_rect);
        self.cr_mark_as_dirty(&rect, comp_data, decode);
        if !*decode {
            return 0;
        }

        if rect.top >= comp_data.bounds_rect.bottom || rect.bottom <= comp_data.bounds_rect.top {
            *decode = false;
            return 0;
        }

        if rect.left >= comp_data.bounds_rect.right || rect.right <= comp_data.bounds_rect.left {
            *decode = false;
            return 0;
        }

        comp_data.rep_len = 0;

        if draw_actor_to_right {
            if !actor_is_scaled {
                lines_to_skip = (comp_data.bounds_rect.left as i32).wrapping_sub(comp_data.x);
            }
            if lines_to_skip > 0 {
                if !ami_or_pc_eng_cost && !c64_cost {
                    comp_data.skip_width -= lines_to_skip;
                    self.cr_skip_cel_lines(comp_data, lines_to_skip);
                    comp_data.x = comp_data.bounds_rect.left as i32;
                }
            } else {
                lines_to_skip = rect.right as i32 - comp_data.bounds_rect.right as i32;
                if lines_to_skip <= 0 {
                    draw_flag = 2;
                } else {
                    comp_data.skip_width -= lines_to_skip;
                }
            }
        } else {
            if !actor_is_scaled {
                if akos_rendering {
                    lines_to_skip = rect.right as i32 - comp_data.bounds_rect.right as i32 + 1;
                } else {
                    lines_to_skip = rect.right as i32 - comp_data.bounds_rect.right as i32;
                }
            }
            if lines_to_skip > 0 {
                if !ami_or_pc_eng_cost && !c64_cost {
                    comp_data.skip_width -= lines_to_skip;
                    self.cr_skip_cel_lines(comp_data, lines_to_skip);
                    comp_data.x = comp_data.bounds_rect.right as i32 - 1;
                }
            } else {
                // V1 games uses 8 x 8 pixels for actors
                if c64_cost {
                    lines_to_skip = (comp_data.bounds_rect.left as i32 - 8) - rect.left as i32;
                } else {
                    lines_to_skip = (comp_data.bounds_rect.left as i32 - 1) - rect.left as i32;
                }
                if lines_to_skip <= 0 {
                    draw_flag = 2;
                } else {
                    comp_data.skip_width -= lines_to_skip;
                }
            }
        }

        if comp_data.skip_width <= 0 {
            *decode = false;
            return 0;
        }

        if rect.left < comp_data.bounds_rect.left {
            rect.left = comp_data.bounds_rect.left;
        }

        if rect.top < comp_data.bounds_rect.top {
            rect.top = comp_data.bounds_rect.top;
        }

        if rect.top > comp_data.bounds_rect.bottom {
            rect.top = comp_data.bounds_rect.bottom;
        }

        if rect.bottom > comp_data.bounds_rect.bottom {
            rect.bottom = comp_data.bounds_rect.bottom;
        }

        if self.costume_renderer.draw_top > rect.top as i32 {
            self.costume_renderer.draw_top = rect.top as i32;
        }
        if self.costume_renderer.draw_bottom < rect.bottom as i32 {
            self.costume_renderer.draw_bottom = rect.bottom as i32;
        }

        if !akos_rendering && (height.wrapping_add(rect.top as i32) >= 256) {
            *decode = false;
            return 2;
        }

        comp_data.dest_ptr = self.costume_renderer.out.get_base_ptr(comp_data.x, comp_data.y);

        draw_flag
    }

    /// `BaseCostumeRenderer::byleRLEDecode` (the old `proc3`), without the
    /// AKOS-only hit test and `xmap` arguments.
    pub fn cr_byle_rle_decode(&mut self, comp_data: &mut ByleRLEData) {
        let src = self.costume_renderer.src_ptr.clone().expect("no cel");
        let mut src_i: usize = 0;
        let mut dst: isize = comp_data.dest_ptr;

        let mut len: u8 = comp_data.rep_len;
        let mut color: u16 = comp_data.rep_color as u16;

        let cr_height = self.costume_renderer.height;
        let scale_x = self.costume_renderer.scale_x;
        let scale_y = self.costume_renderer.scale_y;
        let shadow_mode = self.costume_renderer.shadow_mode;
        let num_strips = self.costume_renderer.num_strips;
        let pitch = self.costume_renderer.out.pitch as isize;
        let table = comp_data.scale_table;

        // reset every column
        let mut y: i32 = comp_data.y;
        let mut height: u16 = cr_height as u16;
        let mut scale_index_y: i32 = comp_data.scale_y_index;

        let mut maskbit: u8 = rev_bit_mask(comp_data.x & 7);
        let mut mask: i32 = comp_data.mask_ptr.wrapping_add(comp_data.x / 8);

        // `if (len) goto StartPos;` -- StartPos is the end of the inner
        // loop's body, just in front of its `while (--len)`.
        let mut start_pos = len != 0;

        loop {
            if !start_pos {
                len = src.at(src_i);
                src_i += 1;
                color = (len >> comp_data.shr) as u16;
                len &= comp_data.mask;
                if len == 0 {
                    len = src.at(src_i);
                    src_i += 1;
                }
            }

            loop {
                if !start_pos {
                    let line = if scale_y == 255 {
                        true
                    } else {
                        let t = table[(scale_index_y & comp_data.scale_index_mask) as usize];
                        scale_index_y = scale_index_y.wrapping_add(1);
                        t < scale_y
                    };
                    if line {
                        let masked = (y < comp_data.bounds_rect.top as i32 || y >= comp_data.bounds_rect.bottom as i32)
                            || (comp_data.x < comp_data.bounds_rect.left as i32
                                || comp_data.x >= comp_data.bounds_rect.right as i32)
                            || (self.cr_mask_read(mask) & maskbit) != 0;

                        if color != 0 && !masked {
                            let mut pcolor: u16;

                            if shadow_mode & 0x20 != 0 {
                                let d = self.cr_out_read(dst);
                                pcolor = self.costume_renderer.shadow_table.as_ref().expect("no shadow table")
                                    [d as usize] as u16;
                            } else {
                                pcolor = self.costume_renderer.palette[color as usize];
                                if pcolor == 13 && self.costume_renderer.shadow_table.is_some() {
                                    let d = self.cr_out_read(dst);
                                    pcolor = self.costume_renderer.shadow_table.as_ref().unwrap()[d as usize] as u16;
                                }
                            }
                            self.cr_out_write(dst, pcolor as u8);
                        }
                        dst += pitch;
                        mask = mask.wrapping_add(num_strips);
                        y += 1;
                    }
                    height = height.wrapping_sub(1);
                    if height == 0 {
                        comp_data.skip_width = comp_data.skip_width.wrapping_sub(1);
                        if comp_data.skip_width == 0 {
                            return;
                        }
                        height = cr_height as u16;
                        y = comp_data.y;

                        scale_index_y = comp_data.scale_y_index;

                        if scale_x == 255 || table[comp_data.scale_x_index as usize] < scale_x {
                            comp_data.x += comp_data.scale_x_step;
                            if comp_data.x < comp_data.bounds_rect.left as i32
                                || comp_data.x >= comp_data.bounds_rect.right as i32
                            {
                                return;
                            }
                            maskbit = rev_bit_mask(comp_data.x & 7);
                            comp_data.dest_ptr += comp_data.scale_x_step as isize;
                        }

                        comp_data.scale_x_index =
                            comp_data.scale_x_index.wrapping_add(comp_data.scale_x_step) & comp_data.scale_index_mask;

                        dst = comp_data.dest_ptr;
                        mask = comp_data.mask_ptr.wrapping_add(comp_data.x / 8);
                    }
                }
                start_pos = false;

                len = len.wrapping_sub(1);
                if len == 0 {
                    break;
                }
            }
        }
    }

    /// `BaseCostumeRenderer::skipCelLines`
    pub fn cr_skip_cel_lines(&mut self, comp_data: &mut ByleRLEData, num: i32) {
        let mut num = num.wrapping_mul(self.costume_renderer.height);
        let mut src = self.costume_renderer.src_ptr.clone().expect("no cel");

        loop {
            comp_data.rep_len = src.at(0);
            src.off += 1;
            comp_data.rep_color = comp_data.rep_len >> comp_data.shr;
            comp_data.rep_len &= comp_data.mask;

            if comp_data.rep_len == 0 {
                comp_data.rep_len = src.at(0);
                src.off += 1;
            }

            num = num.wrapping_sub(comp_data.rep_len as i32);
            if num <= 0 {
                comp_data.rep_len = (1i32.wrapping_sub(num)) as u8;
                self.costume_renderer.src_ptr = Some(src);
                return;
            }
        }
    }
}
