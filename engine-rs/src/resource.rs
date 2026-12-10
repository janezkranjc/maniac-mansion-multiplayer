//! Resources, rooms and objects: port of `resource.cpp`, `resource_v2.cpp`,
//! `resource_v3.cpp`/`resource_v4.cpp` (what v2 inherits), `file_engine.cpp`
//! (`ScummFile`), `room.cpp`, `object.cpp` and `util.cpp`, for Maniac Mansion
//! enhanced (V2, DOS, old bundle: `00.LFL` index + `NN.LFL` rooms, XOR 0xFF).

use crate::*;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

// resource.h
pub const SAFETY_AREA: u32 = 2;
pub const OF_OWNER_MASK: u8 = 0x0F;
pub const OF_STATE_MASK: u8 = 0xF0;
pub const OF_STATE_SHL: u8 = 4;
pub const RES_INVALID_OFFSET: u32 = 0xFFFF_FFFF;

/// `ResTypeMode`
pub const K_DYNAMIC_RES_TYPE_MODE: i32 = 0;
pub const K_STATIC_RES_TYPE_MODE: i32 = 1;
pub const K_SOUND_RES_TYPE_MODE: i32 = 2;

// object.h
pub const K_OBJECT_CLASS_NEVER_CLIP: i32 = 20;
pub const K_OBJECT_CLASS_ALWAYS_CLIP: i32 = 21;
pub const K_OBJECT_CLASS_IGNORE_BOXES: i32 = 22;
pub const K_OBJECT_CLASS_Y_FLIP: i32 = 29;
pub const K_OBJECT_CLASS_X_FLIP: i32 = 30;
pub const K_OBJECT_CLASS_PLAYER: i32 = 31;
pub const K_OBJECT_CLASS_UNTOUCHABLE: i32 = 32;

/// `ObjectStateV2` (plain `int`s like the C++ enum; the state table holds bytes)
pub const K_OBJECT_STATE_PICKUPABLE: i32 = 1;
pub const K_OBJECT_STATE_UNTOUCHABLE: i32 = 2;
pub const K_OBJECT_STATE_LOCKED: i32 = 4;
pub const K_OBJECT_STATE_INTRINSIC: i32 = 8;

/// `FindObjectWhat`
pub const FO_CODE_HEADER: u8 = 1;
pub const FO_IMAGE_HEADER: u8 = 2;
pub const FO_CHECK_ALREADY_LOADED: u8 = 4;

// resource.cpp (file local)
const RF_LOCK: u8 = 0x80;
const RF_USAGE: u8 = 0x7F;
const RF_USAGE_MAX: u8 = RF_USAGE;
const RS_MODIFIED: u8 = 0x10;
const RF_OFFHEAP: u8 = 0x40;

// Other modules' constants this file needs.
const RT_TALKIE: i32 = 20;
const RT_FIRST: i32 = 1;
const RT_INVALID: i32 = 0;

const WIO_NOT_FOUND: i32 = -1;
const WIO_INVENTORY: i32 = 0;
const WIO_ROOM: i32 = 1;
const WIO_LOCAL: i32 = 3;
const WIO_FLOBJECT: i32 = 4;

const V12_X_SHIFT: i32 = 3;
const V12_Y_SHIFT: i32 = 1;

const SIZEOF_BOX_V2: i32 = 8;

const USAGE_BIT_DIRTY: i32 = 96;
const K_MAIN_VIRT_SCREEN: usize = 0;

/// `Gdi::dbObjectMode`
const DB_OBJECT_MODE: u8 = 2 << 2;

const fn mktag(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | d as u32
}

fn read_be32(p: &Ptr, i: usize) -> u32 {
    ((p.at(i) as u32) << 24) | ((p.at(i + 1) as u32) << 16) | ((p.at(i + 2) as u32) << 8) | p.at(i + 3) as u32
}

// ---------------------------------------------------------------------------
// util.cpp
// ---------------------------------------------------------------------------

pub fn assert_range(min: i32, value: i32, max: i32, desc: &str) {
    if value < min || value > max {
        panic!("{} {} is out of bounds ({},{})", desc, value, min, max);
    }
}

/// Convert a new style direction (angle) to an old style one.
pub fn new_dir_to_old_dir(dir: i32) -> i32 {
    if (71..=109).contains(&dir) {
        return 1;
    }
    if (109..=251).contains(&dir) {
        return 2;
    }
    if (251..=289).contains(&dir) {
        return 0;
    }
    3
}

/// Convert an old style direction to a new style one (angle).
pub fn old_dir_to_new_dir(dir: i32) -> i32 {
    assert!((0..=3).contains(&dir));
    const NEW_DIR_TABLE: [i32; 4] = [270, 90, 180, 0];
    NEW_DIR_TABLE[dir as usize]
}

/// Convert an angle to a simple direction.
pub fn to_simple_dir(dir_type: i32, dir: i32) -> i32 {
    if dir_type != 0 {
        const DIRECTIONS: [i16; 8] = [22, 72, 107, 157, 202, 252, 287, 337];
        for i in 0..7 {
            if dir >= DIRECTIONS[i] as i32 && dir <= DIRECTIONS[i + 1] as i32 {
                return i as i32 + 1;
            }
        }
    } else {
        const DIRECTIONS: [i16; 4] = [71, 109, 251, 289];
        for i in 0..3 {
            if dir >= DIRECTIONS[i] as i32 && dir <= DIRECTIONS[i + 1] as i32 {
                return i as i32 + 1;
            }
        }
    }
    0
}

/// Convert a simple direction to an angle.
pub fn from_simple_dir(dir_type: i32, dir: i32) -> i32 {
    if dir_type != 0 {
        dir.wrapping_mul(45)
    } else {
        dir.wrapping_mul(90)
    }
}

/// Normalize the given angle.
pub fn normalize_angle(dir_type: i32, angle: i32) -> i32 {
    let temp = angle.wrapping_add(360) % 360;
    to_simple_dir(dir_type, temp) * if dir_type != 0 { 45 } else { 90 }
}

// ---------------------------------------------------------------------------
// object.h
// ---------------------------------------------------------------------------

/// `ObjectData`. `OBIMoffset`/`OBCDoffset` are `obim_offset`/`obcd_offset`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectData {
    pub obim_offset: u32,
    pub obcd_offset: u32,
    pub walk_x: i16,
    pub walk_y: i16,
    pub obj_nr: u16,
    pub x_pos: i16,
    pub y_pos: i16,
    pub width: u16,
    pub height: u16,
    pub actordir: u8,
    pub parent: u8,
    pub parentstate: u8,
    pub state: u8,
    pub fl_object_index: u8,
    pub flags: u8,
}

/// `RoomHeader` (the `old` layout): read from the room resource at offset 4
/// in old bundle games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomHeader {
    pub width: u16,
    pub height: u16,
    pub num_objects: u16,
}

impl RoomHeader {
    pub fn read(p: &Ptr) -> RoomHeader {
        RoomHeader { width: p.le16(0), height: p.le16(2), num_objects: p.le16(4) }
    }
}

/// `CodeHeader` (the `v5` layout).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeHeader {
    pub obj_id: u16,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    pub flags: u8,
    pub parent: u8,
    pub walk_x: i16,
    pub walk_y: i16,
    pub actordir: u8,
}

impl CodeHeader {
    pub fn read(p: &Ptr) -> CodeHeader {
        CodeHeader {
            obj_id: p.le16(0),
            x: p.at(2),
            y: p.at(3),
            w: p.at(4),
            h: p.at(5),
            flags: p.at(6),
            parent: p.at(7),
            walk_x: p.le16(8) as i16,
            walk_y: p.le16(10) as i16,
            actordir: p.at(12),
        }
    }
}

/// `ImageHeader` (the `old` layout).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageHeader {
    pub obj_id: u16,
    pub image_count: u16,
    pub unk: [u16; 1],
    pub flags: u8,
    pub unk1: u8,
    pub unk2: [u16; 2],
    pub width: u16,
    pub height: u16,
    pub hotspot_num: u16,
    pub hotspot: [Point; 15],
}

impl ImageHeader {
    pub fn read(p: &Ptr) -> ImageHeader {
        let mut hotspot = [Point::default(); 15];
        for (i, h) in hotspot.iter_mut().enumerate() {
            h.x = p.le16(18 + i * 4) as i16;
            h.y = p.le16(20 + i * 4) as i16;
        }
        ImageHeader {
            obj_id: p.le16(0),
            image_count: p.le16(2),
            unk: [p.le16(4)],
            flags: p.at(6),
            unk1: p.at(7),
            unk2: [p.le16(8), p.le16(10)],
            width: p.le16(12),
            height: p.le16(14),
            hotspot_num: p.le16(16),
            hotspot,
        }
    }
}

/// `FindObjectInRoom`. `cdhd` points at the code header inside `obcd`.
#[derive(Clone, Debug, Default)]
pub struct FindObjectInRoom {
    pub cdhd: Option<Ptr>,
    pub obcd: Option<Ptr>,
    pub obim: Option<Ptr>,
    pub roomptr: Option<Ptr>,
}

// ---------------------------------------------------------------------------
// ScummFile (file.h / file_engine.cpp), on top of std::fs
// ---------------------------------------------------------------------------

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

/// `ScummFile`: a read-only file whose bytes are XORed with `encbyte`.
/// The whole file is held in memory; position, end-of-stream and error state
/// behave like the stdio stream the C++ sits on. Sub-files (container files)
/// do not exist in this game and are not ported.
#[derive(Clone, Debug, Default)]
pub struct ScummFile {
    pub encbyte: u8,
    pub debug_name: String,
    base_stream: Option<Vec<u8>>,
    pos: i64,
    eos: bool,
}

impl ScummFile {
    pub fn new() -> ScummFile {
        ScummFile::default()
    }

    pub fn set_enc(&mut self, value: u8) {
        self.encbyte = value;
    }

    /// Open `filename` inside directory `dir`. Like ScummVM's search
    /// manager, falls back to a case-insensitive match of the name.
    pub fn open(&mut self, dir: &str, filename: &str) -> bool {
        let path = std::path::Path::new(dir).join(filename);
        let mut data = std::fs::read(&path).ok();
        if data.is_none() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    if e.file_name().to_string_lossy().eq_ignore_ascii_case(filename) {
                        data = std::fs::read(e.path()).ok();
                        if data.is_some() {
                            break;
                        }
                    }
                }
            }
        }
        self.debug_name = filename.to_string();
        self.pos = 0;
        self.eos = false;
        self.base_stream = data;
        self.base_stream.is_some()
    }

    pub fn close(&mut self) {
        self.base_stream = None;
        self.debug_name.clear();
    }

    pub fn is_open(&self) -> bool {
        self.base_stream.is_some()
    }

    pub fn get_debug_name(&self) -> &str {
        &self.debug_name
    }

    pub fn eos(&self) -> bool {
        self.eos
    }

    pub fn err(&self) -> bool {
        false
    }

    pub fn clear_err(&mut self) {
        self.eos = false;
    }

    pub fn pos(&self) -> i64 {
        self.pos
    }

    pub fn size(&self) -> i64 {
        self.base_stream.as_ref().map_or(0, |d| d.len() as i64)
    }

    pub fn seek(&mut self, offs: i64, whence: i32) -> bool {
        let base = match whence {
            SEEK_END => self.size(),
            SEEK_CUR => self.pos,
            _ => 0,
        };
        let np = base + offs;
        if np < 0 || self.base_stream.is_none() {
            return false;
        }
        self.pos = np;
        self.eos = false;
        true
    }

    /// Reads up to `data.len()` bytes; bytes that could not be read are left
    /// untouched. Returns the number of bytes read.
    pub fn read(&mut self, data: &mut [u8]) -> u32 {
        let enc = self.encbyte;
        let pos = self.pos;
        let mut real_len = 0usize;
        if let Some(src) = self.base_stream.as_ref() {
            if pos >= 0 && (pos as usize) < src.len() {
                let start = pos as usize;
                real_len = data.len().min(src.len() - start);
                data[..real_len].copy_from_slice(&src[start..start + real_len]);
            }
        }
        if real_len < data.len() {
            self.eos = true;
        }
        self.pos += real_len as i64;
        if enc != 0 {
            for b in data[..real_len].iter_mut() {
                *b ^= enc;
            }
        }
        real_len as u32
    }

    pub fn read_byte(&mut self) -> u8 {
        let mut b = [0u8; 1];
        self.read(&mut b);
        b[0]
    }

    pub fn read_uint16_le(&mut self) -> u16 {
        let mut b = [0u8; 2];
        self.read(&mut b);
        u16::from_le_bytes(b)
    }

    pub fn read_uint32_le(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.read(&mut b);
        u32::from_le_bytes(b)
    }

    pub fn read_uint16_be(&mut self) -> u16 {
        let mut b = [0u8; 2];
        self.read(&mut b);
        u16::from_be_bytes(b)
    }

    pub fn read_uint32_be(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.read(&mut b);
        u32::from_be_bytes(b)
    }
}

// ---------------------------------------------------------------------------
// ResourceManager state (resource.h)
// ---------------------------------------------------------------------------

/// `ResourceManager::Resource`
#[derive(Clone, Debug, Default)]
pub struct Resource {
    /// The data of this resource (`_address`), `None` when not loaded.
    pub address: Option<ResData>,
    /// Size of the data (`_size`).
    pub size: u32,
    /// Bit 7: locked. Lower 7 bits: usage counter.
    pub flags: u8,
    pub status: u8,
    /// The room (file) the resource lives in.
    pub roomno: u8,
    /// Offset inside that room, `RES_INVALID_OFFSET` when not in the data files.
    pub roomoffs: u32,
}

impl Resource {
    pub fn new() -> Resource {
        Resource::default()
    }

    pub fn nuke(&mut self) {
        self.address = None;
        self.size = 0;
        self.flags = 0;
        self.status &= !RS_MODIFIED;
    }

    pub fn set_resource_counter(&mut self, counter: u8) {
        self.flags &= RF_LOCK; // Clear lower 7 bits, preserve the lock bit.
        self.flags |= counter; // Update the usage counter
    }

    pub fn get_resource_counter(&self) -> u8 {
        self.flags & RF_USAGE
    }

    pub fn lock(&mut self) {
        self.flags |= RF_LOCK;
    }

    pub fn unlock(&mut self) {
        self.flags &= !RF_LOCK;
    }

    pub fn is_locked(&self) -> bool {
        (self.flags & RF_LOCK) != 0
    }

    pub fn set_modified(&mut self) {
        self.status |= RS_MODIFIED;
    }

    pub fn is_modified(&self) -> bool {
        (self.status & RS_MODIFIED) != 0
    }

    pub fn set_off_heap(&mut self) {
        self.status |= RF_OFFHEAP;
    }

    pub fn set_on_heap(&mut self) {
        self.status &= !RF_OFFHEAP;
    }

    pub fn is_off_heap(&self) -> bool {
        (self.status & RF_OFFHEAP) != 0
    }
}

/// `ResourceManager::ResTypeData`: one resource type and all its resources.
/// Index it like the C++ array: `self.res.types[RT_ROOM as usize][idx]`;
/// it dereferences to the `Vec<Resource>`, so `.get(i)`, `.len()`, `.iter()` work.
#[derive(Clone, Debug, Default)]
pub struct ResTypeData {
    pub mode: i32,
    pub tag: u32,
    pub res: Vec<Resource>,
}

impl ResTypeData {
    pub fn size(&self) -> usize {
        self.res.len()
    }
}

impl Deref for ResTypeData {
    type Target = Vec<Resource>;
    fn deref(&self) -> &Vec<Resource> {
        &self.res
    }
}

impl DerefMut for ResTypeData {
    fn deref_mut(&mut self) -> &mut Vec<Resource> {
        &mut self.res
    }
}

/// The `ResourceManager` state (`_res`). Its methods are `Scumm::res_*`.
#[derive(Clone, Debug)]
pub struct Res {
    /// `_types[rtLast + 1]`
    pub types: Vec<ResTypeData>,
    pub allocated_size: u32,
    pub max_heap_threshold: u32,
    pub min_heap_threshold: u32,
    pub expire_counter: u8,
}

impl Res {
    pub fn new() -> Res {
        Res {
            types: (0..=RT_LAST).map(|_| ResTypeData::default()).collect(),
            allocated_size: 0,
            max_heap_threshold: 0,
            min_heap_threshold: 0,
            expire_counter: 0,
        }
    }
}

impl Default for Res {
    fn default() -> Res {
        Res::new()
    }
}

// ---------------------------------------------------------------------------
// ResourceIterator (generic chunk walker; old bundle rooms do not use it)
// ---------------------------------------------------------------------------

pub struct ResourceIterator {
    size: u32,
    pos: u32,
    ptr: Ptr,
    small_header: bool,
}

impl ResourceIterator {
    pub fn new(searchin: &Ptr, small_header: bool) -> ResourceIterator {
        if small_header {
            ResourceIterator { size: searchin.le32(0), pos: 6, ptr: searchin.add(6), small_header }
        } else {
            ResourceIterator { size: read_be32(searchin, 4), pos: 8, ptr: searchin.add(8), small_header }
        }
    }

    pub fn find_next(&mut self, tag: u32) -> Option<Ptr> {
        let mut result;
        if self.small_header {
            let small_tag = new_tag2_old(tag);
            loop {
                if self.pos >= self.size {
                    return None;
                }
                result = self.ptr.clone();
                let size = result.le32(0);
                if (size as i32) <= 0 {
                    return None; // Avoid endless loop
                }
                self.pos = self.pos.wrapping_add(size);
                self.ptr = self.ptr.add(size as usize);
                if result.le16(4) == small_tag {
                    break;
                }
            }
        } else {
            loop {
                if self.pos >= self.size {
                    return None;
                }
                result = self.ptr.clone();
                let size = read_be32(&result, 4);
                if (size as i32) <= 0 {
                    return None; // Avoid endless loop
                }
                self.pos = self.pos.wrapping_add(size);
                self.ptr = self.ptr.add(size as usize);
                if read_be32(&result, 0) == tag {
                    break;
                }
            }
        }
        Some(result)
    }
}

fn new_tag2_old(new_tag: u32) -> u16 {
    const RMHD: u32 = mktag(b'R', b'M', b'H', b'D');
    const IM00: u32 = mktag(b'I', b'M', b'0', b'0');
    const EXCD: u32 = mktag(b'E', b'X', b'C', b'D');
    const ENCD: u32 = mktag(b'E', b'N', b'C', b'D');
    const SCAL: u32 = mktag(b'S', b'C', b'A', b'L');
    const LSCR: u32 = mktag(b'L', b'S', b'C', b'R');
    const OBCD: u32 = mktag(b'O', b'B', b'C', b'D');
    const OBIM: u32 = mktag(b'O', b'B', b'I', b'M');
    const SMAP: u32 = mktag(b'S', b'M', b'A', b'P');
    const CLUT: u32 = mktag(b'C', b'L', b'U', b'T');
    const BOXD: u32 = mktag(b'B', b'O', b'X', b'D');
    const CYCL: u32 = mktag(b'C', b'Y', b'C', b'L');
    const EPAL: u32 = mktag(b'E', b'P', b'A', b'L');
    const TILE: u32 = mktag(b'T', b'I', b'L', b'E');
    const ZP00: u32 = mktag(b'Z', b'P', b'0', b'0');
    match new_tag {
        RMHD => 0x4448, // HD
        IM00 => 0x4D42, // BM
        EXCD => 0x5845, // EX
        ENCD => 0x4E45, // EN
        SCAL => 0x4153, // SA
        LSCR => 0x534C, // LS
        OBCD => 0x434F, // OC
        OBIM => 0x494F, // OI
        SMAP => 0x4D42, // BM
        CLUT => 0x4150, // PA
        BOXD => 0x5842, // BX
        CYCL => 0x4343, // CC
        EPAL => 0x5053, // SP
        TILE => 0x4C54, // TL
        ZP00 => 0x505A, // ZP
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// MD5 (Common::computeStreamMD5AsString), for the keypad script check
// ---------------------------------------------------------------------------

fn md5_as_string(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
        14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15,
        21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8,
        0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340,
        0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87,
        0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039,
        0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92,
        0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.chunks(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (mut f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for v in [a0, b0, c0, d0] {
        for b in v.to_le_bytes() {
            out.push_str(&format!("{:02x}", b));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// ResourceManager methods (`_res->fooBar()` is `self.res_foo_bar()`)
// ---------------------------------------------------------------------------

impl Scumm {
    pub fn res_set_heap_threshold(&mut self, min: i32, max: i32) {
        assert!(0 < max);
        assert!(min <= max);
        self.res.max_heap_threshold = max as u32;
        self.res.min_heap_threshold = min as u32;
    }

    pub fn res_get_heap_size(&self) -> u32 {
        self.res.allocated_size
    }

    pub fn res_alloc_res_type_data(&mut self, type_: i32, tag: u32, num: i32, mode: i32) {
        assert!(type_ >= 0 && (type_ as usize) < self.res.types.len());

        if num >= 8000 {
            panic!("Too many {} resources ({}) in directory", name_of_res_type(type_), num);
        }

        let t = &mut self.res.types[type_ as usize];
        t.mode = mode;
        t.tag = tag;

        // If there was data in there, let's clear it out completely.
        t.res.clear();
        t.res.resize(num as usize, Resource::new());
    }

    pub fn res_free_resources(&mut self) {
        for type_ in RT_FIRST..=RT_LAST {
            let mut idx = self.res.types[type_ as usize].size();
            while idx > 0 {
                idx -= 1;
                if self.res_is_resource_loaded(type_, idx as i32) {
                    self.res_nuke_resource(type_, idx as i32);
                }
            }
            self.res.types[type_ as usize].res.clear();
        }
    }

    /// `_res->createResource(type, idx, size)` followed by filling the new
    /// buffer with `data`.
    ///
    /// As in the C++ (version <= 2), an already loaded sound, script or
    /// costume is *not* reallocated: the C++ hands back the old buffer and the
    /// caller writes the new bytes over it, so the old size (and flags) stay.
    pub fn res_create_resource(&mut self, type_: i32, idx: i32, data: Vec<u8>) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        let t = type_ as usize;
        let i = idx as u16 as usize;
        let size = data.len() as u32;

        // Nuking and reloading a resource can be harmful in some cases. For
        // instance, Zak tries to reload the intro music while it's playing.
        if type_ == RT_SOUND || type_ == RT_SCRIPT || type_ == RT_COSTUME {
            if let Some(old) = self.res.types[t][i].address.clone() {
                let mut merged: Vec<u8> = (*old).clone();
                let n = merged.len().min(data.len());
                merged[..n].copy_from_slice(&data[..n]);
                self.res.types[t][i].address = Some(Rc::new(merged));
                return;
            }
        }

        self.res_nuke_resource(type_, idx);

        self.res_expire_resources(size);

        self.res.allocated_size = self.res.allocated_size.wrapping_add(size);

        self.res.types[t][i].address = Some(Rc::new(data));
        self.res.types[t][i].size = size;
        self.res_set_resource_counter(type_, idx, 1);
    }

    /// Replaces the bytes of a resource that the C++ modifies in place.
    /// Flags and counters are left alone. (Not a C++ function.)
    pub fn res_set_data(&mut self, type_: i32, idx: i32, data: Vec<u8>) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        let r = &mut self.res.types[type_ as usize][idx as u16 as usize];
        let size = data.len() as u32;
        self.res.allocated_size = self.res.allocated_size.wrapping_sub(r.size).wrapping_add(size);
        r.address = Some(Rc::new(data));
        r.size = size;
    }

    pub fn res_nuke_resource(&mut self, type_: i32, idx: i32) {
        let r = &mut self.res.types[type_ as usize][idx as u16 as usize];
        if r.address.is_some() {
            self.res.allocated_size = self.res.allocated_size.wrapping_sub(r.size);
            r.nuke();
        }
    }

    pub fn res_is_resource_loaded(&self, type_: i32, idx: i32) -> bool {
        if !self.res_validate_resource(type_, idx) {
            return false;
        }
        self.res.types[type_ as usize][idx as u16 as usize].address.is_some()
    }

    pub fn res_lock(&mut self, type_: i32, idx: i32) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        self.res.types[type_ as usize][idx as u16 as usize].lock();
    }

    pub fn res_unlock(&mut self, type_: i32, idx: i32) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        self.res.types[type_ as usize][idx as u16 as usize].unlock();
    }

    pub fn res_is_locked(&self, type_: i32, idx: i32) -> bool {
        if !self.res_validate_resource(type_, idx) {
            return false;
        }
        self.res.types[type_ as usize][idx as u16 as usize].is_locked()
    }

    pub fn res_set_modified(&mut self, type_: i32, idx: i32) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        self.res.types[type_ as usize][idx as u16 as usize].set_modified();
    }

    pub fn res_is_modified(&self, type_: i32, idx: i32) -> bool {
        if !self.res_validate_resource(type_, idx) {
            return false;
        }
        self.res.types[type_ as usize][idx as u16 as usize].is_modified()
    }

    pub fn res_set_off_heap(&mut self, type_: i32, idx: i32) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        self.res.types[type_ as usize][idx as u16 as usize].set_off_heap();
    }

    pub fn res_set_on_heap(&mut self, type_: i32, idx: i32) {
        if !self.res_validate_resource(type_, idx) {
            return;
        }
        self.res.types[type_ as usize][idx as u16 as usize].set_on_heap();
    }

    pub fn res_is_off_heap(&self, type_: i32, idx: i32) -> bool {
        if !self.res_validate_resource(type_, idx) {
            return false;
        }
        self.res.types[type_ as usize][idx as u16 as usize].is_off_heap()
    }

    /// Increments `_expireCounter`; when it overflows (every 256 calls) the
    /// counters of all resources are increased.
    pub fn res_increase_expire_counter(&mut self) {
        self.res.expire_counter = self.res.expire_counter.wrapping_add(1);
        if self.res.expire_counter == 0 {
            // overflow?
            self.res_increase_resource_counters();
        }
    }

    pub fn res_increase_resource_counters(&mut self) {
        for type_ in RT_FIRST..=RT_LAST {
            let mut idx = self.res.types[type_ as usize].size();
            while idx > 0 {
                idx -= 1;
                let counter = self.res.types[type_ as usize][idx].get_resource_counter();
                if counter != 0 && counter < RF_USAGE_MAX {
                    self.res.types[type_ as usize][idx].set_resource_counter(counter + 1);
                }
            }
        }
    }

    pub fn res_set_resource_counter(&mut self, type_: i32, idx: i32, counter: u8) {
        self.res.types[type_ as usize][idx as u16 as usize].set_resource_counter(counter);
    }

    /// `validateResource(str, type, idx)`; the string was only for the warning.
    pub fn res_validate_resource(&self, type_: i32, idx: i32) -> bool {
        if type_ < RT_FIRST || type_ > RT_LAST || (idx as u16 as usize) >= self.res.types[type_ as usize].size() {
            return false;
        }
        true
    }

    pub fn res_expire_resources(&mut self, size: u32) {
        if self.res.expire_counter != 0xFF {
            self.res.expire_counter = 0xFF;
            self.res_increase_resource_counters();
        }

        if size.wrapping_add(self.res.allocated_size) < self.res.max_heap_threshold {
            return;
        }

        loop {
            let mut best_type = RT_INVALID;
            let mut best_counter: u8 = 2;
            let mut best_res: i32 = 0;

            for type_ in RT_FIRST..=RT_LAST {
                if self.res.types[type_ as usize].mode != K_DYNAMIC_RES_TYPE_MODE {
                    // Resources of this type can be reloaded from the data files,
                    // so we can potentially unload them to free memory.
                    let mut idx = self.res.types[type_ as usize].size();
                    while idx > 0 {
                        idx -= 1;
                        let (counter, locked, loaded, off_heap) = {
                            let tmp = &self.res.types[type_ as usize][idx];
                            (tmp.get_resource_counter(), tmp.is_locked(), tmp.address.is_some(), tmp.is_off_heap())
                        };
                        if !locked
                            && counter >= best_counter
                            && loaded
                            && !self.is_resource_in_use(type_, idx as i32)
                            && !off_heap
                        {
                            best_counter = counter;
                            best_type = type_;
                            best_res = idx as i32;
                        }
                    }
                }
            }

            if best_type == RT_INVALID {
                break;
            }
            self.res_nuke_resource(best_type, best_res);
            if !(size.wrapping_add(self.res.allocated_size) > self.res.min_heap_threshold) {
                break;
            }
        }

        self.res_increase_resource_counters();
    }
}

fn name_of_res_type(type_: i32) -> String {
    match type_ {
        RT_ROOM => "Room".into(),
        RT_SCRIPT => "Script".into(),
        RT_COSTUME => "Costume".into(),
        RT_SOUND => "Sound".into(),
        RT_INVENTORY => "Inventory".into(),
        RT_CHARSET => "Charset".into(),
        RT_STRING => "String".into(),
        RT_VERB => "Verb".into(),
        RT_ACTOR_NAME => "ActorName".into(),
        RT_BUFFER => "Buffer".into(),
        RT_SCALE_TABLE => "ScaleTable".into(),
        RT_TEMP => "Temp".into(),
        RT_FL_OBJECT => "FlObject".into(),
        RT_MATRIX => "Matrix".into(),
        RT_BOX => "Box".into(),
        RT_OBJECT_NAME => "ObjectName".into(),
        RT_ROOM_SCRIPTS => "RoomScripts".into(),
        RT_ROOM_IMAGE => "RoomImage".into(),
        RT_IMAGE => "Image".into(),
        RT_TALKIE => "Talkie".into(),
        21 => "SpoolBuffer".into(),
        _ => format!("rt{}", type_),
    }
}

// ---------------------------------------------------------------------------
// resource.cpp / resource_v2.cpp / resource_v3.cpp / resource_v4.cpp
// ---------------------------------------------------------------------------

impl Scumm {
    /// `generateFilename(room)` (metaengine.cpp): Maniac Mansion V2 uses the
    /// pattern `%.2d.LFL` with the room number.
    pub fn generate_filename(&self, room: i32) -> String {
        format!("{:02}.LFL", room)
    }

    /// Open a room
    pub fn open_room(&mut self, room: i32) {
        assert!(room >= 0);

        // Don't load the same room again
        if self.last_loaded_room == room {
            return;
        }
        self.last_loaded_room = room;

        // Room -1 means close file
        if room == -1 {
            self.delete_room_offsets();
            self.file_handle.close();
            return;
        }

        // Load the disk number / room offs (special case for room 0 exists because
        // room 0 contains the data which is used to create the roomno / roomoffs
        // tables -- hence obviously we mustn't use those when loading room 0.
        let disk_number: u32 = if room != 0 { self.res.types[RT_ROOM as usize][room as usize].roomno as u32 } else { 0 };
        let room_offs: u32 = if room != 0 { self.res.types[RT_ROOM as usize][room as usize].roomoffs } else { 0 };

        while room_offs != RES_INVALID_OFFSET {
            if room_offs != 0 && room != 0 {
                self.file_offset = self.res.types[RT_ROOM as usize][room as usize].roomoffs;
                return;
            }

            let filename = self.generate_filename(room);

            // Try to open the file
            let enc_byte = self.get_enc_byte(room);
            let result = self.open_resource_file(&filename, enc_byte);

            if result {
                if room == 0 {
                    return;
                }
                self.delete_room_offsets();
                self.read_rooms_offsets();
                self.file_offset = self.res.types[RT_ROOM as usize][room as usize].roomoffs;

                if self.file_offset != 8 {
                    return;
                }

                panic!("Room {} not in {}", room, filename);
            }
            self.ask_for_disk(&filename, disk_number as i32);
        }

        loop {
            let buf = format!("{:03}.lfl", room);
            let enc_byte: u8 = 0;
            if self.open_resource_file(&buf, enc_byte) {
                break;
            }
            self.ask_for_disk(&buf, disk_number as i32);
        }

        self.delete_room_offsets();
        self.file_offset = 0; // start of file
    }

    pub fn close_room(&mut self) {
        if self.last_loaded_room != -1 {
            self.last_loaded_room = -1;
            self.delete_room_offsets();
            self.file_handle.close();
        }
    }

    /// Delete the currently loaded room offsets.
    pub fn delete_room_offsets(&mut self) {
        for i in 0..self.num_rooms {
            let r = &mut self.res.types[RT_ROOM as usize][i as usize];
            if r.roomoffs != RES_INVALID_OFFSET {
                r.roomoffs = 0;
            }
        }
    }

    /// `ScummEngine_v3::readRoomsOffsets`: nothing to read in old games.
    pub fn read_rooms_offsets(&mut self) {}

    /// `openFile(*_fileHandle, filename, true)`: there is no container file.
    pub fn open_file(&mut self, filename: &str) -> bool {
        self.file_handle.close();
        let dir = self.game_dir.clone();
        self.file_handle.open(&dir, filename)
    }

    pub fn get_enc_byte(&self, _room: i32) -> u8 {
        // GF_USE_KEY, version <= 3
        0xFF
    }

    pub fn open_resource_file(&mut self, filename: &str, enc_byte: u8) -> bool {
        if self.open_file(filename) {
            self.file_handle.set_enc(enc_byte);
            return true;
        }
        false
    }

    pub fn ask_for_disk(&mut self, filename: &str, _disknum: i32) {
        panic!("Cannot find file: '{}'", filename);
    }

    /// `ScummEngine_v2::readIndexFile`
    pub fn read_index_file(&mut self) {
        self.close_room();
        self.open_room(0);

        let magic = self.file_handle.read_uint16_le() as i32;

        match magic {
            0x0100 => {
                // Enhanced V2 game detected
                self.read_enhanced_index_file();
            }
            _ => {
                panic!("Unknown magic id (0x{:X}) - this version is unsupported", magic);
            }
        }

        self.close_room();
    }

    /// `ScummEngine_v2::readEnhancedIndexFile`
    pub fn read_enhanced_index_file(&mut self) {
        self.num_global_objects = self.file_handle.read_uint16_le() as i32;
        self.file_handle.seek(self.num_global_objects as i64, SEEK_CUR);
        self.num_rooms = self.file_handle.read_byte() as i32;
        self.file_handle.seek(self.num_rooms as i64 * 3, SEEK_CUR);
        self.num_costumes = self.file_handle.read_byte() as i32;
        self.file_handle.seek(self.num_costumes as i64 * 3, SEEK_CUR);
        self.num_scripts = self.file_handle.read_byte() as i32;
        self.file_handle.seek(self.num_scripts as i64 * 3, SEEK_CUR);
        self.num_sounds = self.file_handle.read_byte() as i32;

        self.file_handle.clear_err();
        self.file_handle.seek(0, SEEK_SET);

        self.read_maxs(0);
        self.allocate_arrays();

        self.file_handle.read_uint16_le(); // version magic number
        self.read_global_objects();
        self.read_res_type_list(RT_ROOM);
        self.read_res_type_list(RT_COSTUME);
        self.read_res_type_list(RT_SCRIPT);
        self.read_res_type_list(RT_SOUND);
    }

    /// `ScummEngine_v2::readGlobalObjects`
    pub fn read_global_objects(&mut self) {
        let num = self.file_handle.read_uint16_le() as i32;
        assert!(num == self.num_global_objects);

        for i in 0..num as usize {
            let tmp = self.file_handle.read_byte();
            self.object_owner_table[i] = tmp & OF_OWNER_MASK;
            self.object_state_table[i] = tmp >> OF_STATE_SHL;
        }
    }

    /// `ScummEngine_v3old::readResTypeList`
    pub fn read_res_type_list(&mut self, type_: i32) -> i32 {
        let num = self.file_handle.read_byte() as u32;

        if num >= 0xFF {
            panic!("Too many {}s ({}) in directory", name_of_res_type(type_), num);
        }

        let t = type_ as usize;
        if type_ == RT_ROOM {
            for idx in 0..num as usize {
                self.res.types[t][idx].roomno = idx as u8;
            }
            self.file_handle.seek(num as i64, SEEK_CUR);
        } else {
            for idx in 0..num as usize {
                self.res.types[t][idx].roomno = self.file_handle.read_byte();
            }
        }
        for idx in 0..num as usize {
            let mut offs = self.file_handle.read_uint16_le() as u32;
            if offs == 0xFFFF {
                offs = RES_INVALID_OFFSET;
            }
            self.res.types[t][idx].roomoffs = offs;
        }

        num as i32
    }

    /// `ScummEngine_v4::readMAXS`
    pub fn read_maxs(&mut self, _block_size: i32) {
        self.num_variables = 800; // 800
        self.num_bit_variables = 4096; // 2048
        self.num_local_objects = 200; // 200
        self.num_array = 50;
        self.num_verbs = 100;
        self.num_new_names = 50;
        self.object_room_table = Vec::new();
        self.num_charsets = 9; // 9
        self.num_inventory = 80; // 80
        self.num_global_scripts = 200;
        self.num_fl_object = 50;

        self.shadow_palette_size = 256;

        self.shadow_palette = vec![0u8; self.shadow_palette_size as usize];
    }

    pub fn allocate_arrays(&mut self) {
        self.object_owner_table = vec![0u8; self.num_global_objects as usize];
        self.object_state_table = vec![0u8; self.num_global_objects as usize];
        self.class_data = vec![0u32; self.num_global_objects as usize];
        self.new_names = vec![0u16; self.num_new_names as usize];

        self.inventory = vec![0u16; self.num_inventory as usize];
        self.verbs = (0..self.num_verbs).map(|_| VerbSlot::default()).collect();
        self.objs = vec![ObjectData::default(); self.num_local_objects as usize];
        // _roomVars: _numRoomVariables is 0 outside HE games.
        self.scumm_vars = vec![0i32; self.num_variables as usize];
        self.bit_vars = vec![0u8; (self.num_bit_variables >> 3) as usize];

        self.res_alloc_res_type_data(RT_COSTUME, mktag(b'C', b'O', b'S', b'T'), self.num_costumes, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_ROOM, mktag(b'R', b'O', b'O', b'M'), self.num_rooms, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_ROOM_IMAGE, mktag(b'R', b'M', b'I', b'M'), self.num_rooms, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_ROOM_SCRIPTS, mktag(b'R', b'M', b'S', b'C'), self.num_rooms, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_SOUND, mktag(b'S', b'O', b'U', b'N'), self.num_sounds, K_SOUND_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_SCRIPT, mktag(b'S', b'C', b'R', b'P'), self.num_scripts, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_CHARSET, mktag(b'C', b'H', b'A', b'R'), self.num_charsets, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_OBJECT_NAME, 0, self.num_new_names, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_INVENTORY, 0, self.num_inventory, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_TEMP, 0, 10, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_SCALE_TABLE, 0, 5, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_ACTOR_NAME, 0, self.num_actors as i32, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_VERB, 0, self.num_verbs, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_STRING, 0, self.num_array, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_FL_OBJECT, 0, self.num_fl_object, K_DYNAMIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_MATRIX, 0, 10, K_DYNAMIC_RES_TYPE_MODE);
        // _numImages and _numTalkies are 0.
        self.res_alloc_res_type_data(RT_IMAGE, mktag(b'A', b'W', b'I', b'Z'), 0, K_STATIC_RES_TYPE_MODE);
        self.res_alloc_res_type_data(RT_TALKIE, mktag(b'T', b'L', b'K', b'E'), 0, K_STATIC_RES_TYPE_MODE);
    }

    /// `ScummEngine_v2::loadCharset`: V2 font resources are hardcoded into the engine.
    pub fn load_charset(&mut self, _num: i32) {}

    pub fn ensure_resource_loaded(&mut self, type_: i32, idx: i32) {
        let mut idx = idx as u16;

        if type_ == RT_ROOM && idx > 0x7F {
            idx = self.resource_mapper[(idx & 0x7F) as usize] as u16;
        }

        if type_ != RT_CHARSET && idx == 0 {
            return;
        }

        if (idx as usize) <= self.res.types[type_ as usize].size()
            && self.res.types[type_ as usize].res.get(idx as usize).map_or(false, |r| r.address.is_some())
        {
            return;
        }

        self.load_resource(type_, idx as i32);
    }

    pub fn load_resource(&mut self, type_: i32, idx: i32) -> i32 {
        let idx = idx as u16;

        if type_ == RT_CHARSET {
            self.load_charset(idx as i32);
            return 1;
        }

        if (idx as usize) >= self.res.types[type_ as usize].size() {
            panic!(
                "{} {} undefined {}",
                name_of_res_type(type_),
                idx,
                self.res.types[type_ as usize].size()
            );
        }

        let mut room_nr = self.get_resource_room_nr(type_, idx as i32);

        if room_nr == 0 {
            room_nr = self.room_resource;
        }

        let file_offs = self.get_resource_room_offset(type_, idx as i32);
        if file_offs == RES_INVALID_OFFSET {
            return 0;
        }

        self.open_room(room_nr);

        self.file_handle.seek(file_offs.wrapping_add(self.file_offset) as i64, SEEK_SET);

        // GF_OLD_BUNDLE
        let size: u32;
        // WORKAROUND: Apple //gs MM has malformed sound resource #68
        if self.file_handle.pos() + 2 > self.file_handle.size() {
            size = 0;
        } else {
            size = self.file_handle.read_uint16_le() as u32;
            self.file_handle.seek(-2, SEEK_CUR);
        }

        let mut buf = vec![0u8; size as usize];
        self.file_handle.read(&mut buf);
        self.res_create_resource(type_, idx as i32, buf);

        self.apply_workaround_if_needed(type_, idx as i32);

        // NB: The workaround may have changed the resource size, so don't rely on 'size' after this.

        if self.file_handle.err() || self.file_handle.eos() {
            panic!("Cannot read resource");
        }

        1
    }

    pub fn get_resource_room_nr(&self, type_: i32, idx: i32) -> i32 {
        if type_ == RT_ROOM {
            return idx as u16 as i32;
        }
        self.res.types[type_ as usize][idx as u16 as usize].roomno as i32
    }

    pub fn get_resource_room_offset(&self, type_: i32, idx: i32) -> u32 {
        if type_ == RT_ROOM {
            return 0;
        }
        self.res.types[type_ as usize][idx as u16 as usize].roomoffs
    }

    pub fn get_resource_size(&mut self, type_: i32, idx: i32) -> i32 {
        let ptr = self.get_resource_address(type_, idx);
        assert!(ptr.is_some());
        self.res.types[type_ as usize][idx as u16 as usize].size as i32
    }

    pub fn get_resource_address(&mut self, type_: i32, idx: i32) -> Option<ResData> {
        if !self.res_validate_resource(type_, idx) {
            return None;
        }
        let t = type_ as usize;
        let i = idx as u16 as usize;

        // If the resource is missing, but loadable from the game data files, try to do so.
        if self.res.types[t][i].address.is_none() && self.res.types[t].mode != K_DYNAMIC_RES_TYPE_MODE {
            self.ensure_resource_loaded(type_, idx);
        }

        let ptr = self.res.types[t][i].address.clone()?;

        self.res_set_resource_counter(type_, idx, 1);

        Some(ptr)
    }

    pub fn get_string_address(&mut self, idx: i32) -> Option<ResData> {
        self.get_resource_address(RT_STRING, idx)
    }

    pub fn get_string_address_var(&mut self, i: i32) -> Option<ResData> {
        let idx = self.scumm_vars[i as usize];
        self.get_string_address(idx)
    }

    /// `findResourceData` must not be used in old bundle games.
    pub fn find_resource_data(&mut self, _tag: u32, _ptr: Option<&Ptr>) -> Option<Ptr> {
        panic!("findResourceData must not be used in GF_OLD_BUNDLE games");
    }

    /// `getResourceDataSize` (old bundle: 16 bit size, 4 byte header).
    pub fn get_resource_data_size(&self, ptr: Option<&Ptr>) -> i32 {
        match ptr {
            None => 0,
            Some(p) => p.le16(0) as i32 - self.resource_header_size,
        }
    }

    /// `findResource`: walks big-endian tagged chunks. Old bundle data has
    /// none; only the (unreachable) floating object code refers to it.
    pub fn find_resource(&mut self, tag: u32, searchin: Option<&Ptr>) -> Option<Ptr> {
        let searchin = match searchin {
            Some(p) => p,
            None => panic!("findResource: searchin is null"),
        };
        let mut p = searchin.add(4);
        let totalsize = read_be32(&p, 0);
        let mut curpos: u32 = 8;
        p = p.add(4);

        while curpos < totalsize {
            if read_be32(&p, 0) == tag {
                return Some(p);
            }

            let size = read_be32(&p, 4);
            if (size as i32) <= 0 {
                panic!("({:08X}) Not found in {}... illegal block len {}", tag, 0, size);
            }

            curpos = curpos.wrapping_add(size);
            p = p.add(size as usize);
        }

        None
    }

    /// `loadPtrToResource(type, idx, source)`. `None` is the C++ null source:
    /// the string is taken from the script pointer, which is then advanced
    /// past it.
    pub fn load_ptr_to_resource(&mut self, type_: i32, idx: i32, source: Option<&[u8]>) {
        self.res_nuke_resource(type_, idx);

        match source {
            None => {
                // resStrLen(nullptr) refreshes the script pointer itself.
                let len = self.res_str_len_script() + 1;
                if len <= 0 {
                    return;
                }
                let sp = self.script_pointer;
                let data: Vec<u8> = match self.script_org_pointer.as_ref() {
                    Some(d) => (0..len as usize).map(|i| d.get(sp + i).copied().unwrap_or(0)).collect(),
                    None => vec![0u8; len as usize],
                };
                self.res_create_resource(type_, idx, data);

                // Need to refresh the script pointer, since createResource may
                // have caused the script resource to expire.
                self.refresh_script_pointer();
                self.script_pointer += len as usize;
            }
            Some(source) => {
                let len = self.res_str_len(source) + 1;
                if len <= 0 {
                    return;
                }
                let data: Vec<u8> = (0..len as usize).map(|i| source.get(i).copied().unwrap_or(0)).collect();
                self.res_create_resource(type_, idx, data);
            }
        }
    }

    pub fn is_resource_in_use(&mut self, type_: i32, idx: i32) -> bool {
        if !self.res_validate_resource(type_, idx) {
            return false;
        }
        let idx = idx as u16 as i32;
        match type_ {
            RT_ROOM | RT_ROOM_IMAGE | RT_ROOM_SCRIPTS => self.room_resource == (idx as u8) as i32,
            RT_SCRIPT => self.is_script_in_use(idx),
            RT_COSTUME => self.is_costume_in_use(idx),
            RT_SOUND => self.snd_is_sound_in_use(idx),
            RT_CHARSET => self.charset_get_cur_id() == idx,
            RT_IMAGE => self.res_is_modified(type_, idx),
            _ => false,
        }
    }

    pub fn apply_workaround_if_needed(&mut self, type_: i32, idx: i32) {
        // The resource isn't always loaded into memory, in which case no
        // workaround is needed.
        if !self.res_is_resource_loaded(type_, idx) {
            return;
        }

        let size = self.get_resource_size(type_, idx);

        // kEnhMinorBugFixes is enabled.
        if type_ == RT_SCRIPT && idx == 44 && size == 199 {
            // WORKAROUND: There is a cracked version of Maniac Mansion v2 that
            // attempts to remove the security door copy protection. With it, any
            // code is accepted as long as you get the last digit wrong.
            // Unfortunately, it changes a script that is used by all keypads in the
            // game, which means some puzzles are completely nerfed.
            //
            // Even worse, this is the version that GOG and Steam are selling.
            let data = match self.get_resource_address(type_, idx) {
                Some(d) => d,
                None => return,
            };

            if data.get(184).copied().unwrap_or(0) == 0 {
                let n = (size as usize).min(data.len());
                let md5 = md5_as_string(&data[..n]);

                if md5 == "11adc9b47497b26ac2b9627e0982b3fe" {
                    // Removing bad copy protection crack from keypad script
                    let mut patched: Vec<u8> = (*data).clone();
                    patched[184] = 1;
                    self.res_set_data(type_, idx, patched);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// room.cpp
// ---------------------------------------------------------------------------

impl Scumm {
    /// Start a 'scene' by loading the specified room with the given main actor.
    /// The actor is placed next to the object indicated by objectNr (V5+ only;
    /// both `a` and `object_nr` are unused in V2).
    pub fn start_scene(&mut self, room: i32, _a: Option<usize>, _object_nr: i32) {
        self.stop_talk();

        self.fade_out(self.switch_room_effect2 as i32);
        self.new_effect = self.switch_room_effect;

        if self.current_script != 0xFF {
            let where_ = self.vm.slot[self.current_script as usize].where_ as i32;
            if where_ == WIO_ROOM || where_ == WIO_FLOBJECT {
                // nukeArrays() does nothing outside HE games.
                self.current_script = 0xFF;
            } else if where_ == WIO_LOCAL {
                self.current_script = 0xFF;
            }
        }

        if self.var_new_room != 0xFF {
            self.scumm_vars[self.var_new_room as usize] = room;
        }

        self.mp_hand_over_room_scripts();
        self.run_exit_script();

        self.kill_scripts_and_resources();

        self.clear_draw_queues();

        // (_roomVars and nukeArrays(0xFF): HE only.)

        // I don't know if this also belongs into v0, so I limit it to v1/2.
        self.reset_sentence();

        for i in 1..self.num_actors as i32 {
            let actor_room = self.actors[i as usize].room as i32;
            if self.mp_room_visible_elsewhere(actor_room) {
                continue;
            }
            self.a_hide_actor(i as usize);
        }

        for i in 0..256usize {
            self.room_palette[i] = i as u8;
            if !self.shadow_palette.is_empty() {
                self.shadow_palette[i] = i as u8;
            }
        }
        self.set_dirty_colors(0, 255);

        self.scumm_vars[self.var_room as usize] = room;
        self.full_redraw = true;

        self.res_increase_resource_counters();

        self.current_room = room as u8;
        self.scumm_vars[self.var_room as usize] = room;

        if room >= 0x80 {
            self.room_resource = self.resource_mapper[(room & 0x7F) as usize] as i32;
        } else {
            self.room_resource = room;
        }

        if self.var_room_resource != 0xFF {
            self.scumm_vars[self.var_room_resource as usize] = self.room_resource;
        }

        if room != 0 {
            self.ensure_resource_loaded(RT_ROOM, room);
        }

        self.clear_room_objects();

        if self.current_room == 0 {
            self.encd_offs = 0;
            self.excd_offs = 0;
            self.num_objects_in_room = 0;
            return;
        }

        self.setup_room_sub_blocks();
        self.reset_room_sub_blocks();

        self.init_bg_buffers(self.room_height);

        self.reset_room_objects();

        if self.var_room_width != 0xFF && self.var_room_height != 0xFF {
            self.scumm_vars[self.var_room_width as usize] = self.room_width;
            self.scumm_vars[self.var_room_height as usize] = self.room_height;
        }

        if self.var_camera_min_x != 0xFF {
            self.scumm_vars[self.var_camera_min_x as usize] = self.screen_width / 2;
        }
        if self.var_camera_max_x != 0xFF {
            self.scumm_vars[self.var_camera_max_x as usize] = self.room_width - (self.screen_width / 2);
        }

        self.camera.mode = 1; // kNormalCameraMode
        let half_height = (self.screen_height / 2) as i16;
        self.camera.dest.y = half_height;
        self.camera.cur.y = half_height;

        if self.room_resource == 0 {
            return;
        }

        for v in self.gfx_usage_bits.iter_mut() {
            *v = 0;
        }

        self.show_actors();

        self.ego_positioned = false;

        self.run_entry_script();
        self.run_script(5, false, false, None, 0);

        self.do_effect = true;
    }

    /// `ScummEngine_v3old::setupRoomSubBlocks`: init some static room data
    /// after a room has been loaded.
    pub fn setup_room_sub_blocks(&mut self) {
        self.encd_offs = 0;
        self.excd_offs = 0;
        self.epal_offs = 0;
        self.clut_offs = 0;
        self.pals_offs = 0;

        // Determine the room and room script base address
        let roomptr = match self.get_resource_address(RT_ROOM, self.room_resource) {
            Some(d) => Ptr::new(d, 0),
            None => panic!("Room {}: data not found (room.cpp)", self.room_resource),
        };

        //
        // Determine the room dimensions (width/height)
        //
        let rmhd = RoomHeader::read(&roomptr.add(4));
        self.room_width = rmhd.width as i32;
        self.room_height = rmhd.height as i32;
        self.num_objects_in_room = roomptr.at(20) as i32;

        //
        // Find the room image data
        //
        self.im00_offs = roomptr.le16(0x0A) as u32;

        //
        // Look for an exit script
        //
        self.excd_offs = roomptr.le16(0x18) as u32;

        //
        // Look for an entry script
        //
        self.encd_offs = roomptr.le16(0x1A) as u32;

        //
        // Setup local scripts
        //

        // Determine the room script base address
        let roomptr = match self.get_resource_address(RT_ROOM, self.room_resource) {
            Some(d) => Ptr::new(d, 0),
            None => panic!("Room {}: data not found (room.cpp)", self.room_resource),
        };

        for v in self.local_script_offsets.iter_mut() {
            *v = 0;
        }

        let num_objects = roomptr.at(20) as usize;
        let mut num_sounds = roomptr.at(22) as i32;
        let mut num_scripts = roomptr.at(23) as i32;
        let mut ptr = 28 + num_objects * 4;
        while num_sounds != 0 {
            num_sounds -= 1;
            let id = roomptr.at(ptr) as i32;
            ptr += 1;
            self.load_resource(RT_SOUND, id);
        }
        while num_scripts != 0 {
            num_scripts -= 1;
            let id = roomptr.at(ptr) as i32;
            ptr += 1;
            self.load_resource(RT_SCRIPT, id);
        }

        self.gdi_room_changed(&roomptr);
    }

    /// `ScummEngine_v3old::resetRoomSubBlocks`: init some dynamic room data
    /// after a room has been loaded (boxes).
    pub fn reset_room_sub_blocks(&mut self) {
        // Determine the room and room script base address
        let roomptr = match self.get_resource_address(RT_ROOM, self.room_resource) {
            Some(d) => Ptr::new(d, 0),
            None => panic!("Room {}: data not found (room.cpp)", self.room_resource),
        };

        //
        // Load box data
        //
        self.res_nuke_resource(RT_MATRIX, 1);
        self.res_nuke_resource(RT_MATRIX, 2);

        let mut ptr = roomptr.add(roomptr.at(0x15) as usize);
        {
            let num_of_boxes: u8 = ptr.at(0);
            let mut size: i32 = num_of_boxes as i32 * SIZEOF_BOX_V2 + 1;

            let data: Vec<u8> = (0..size as usize).map(|i| ptr.at(i)).collect();
            self.res_create_resource(RT_MATRIX, 2, data);

            ptr = ptr.add(size as usize);
            size = num_of_boxes as i32 * (num_of_boxes as i32 + 1);

            if size > 0 {
                // do this :)
                let data: Vec<u8> = (0..size as usize).map(|i| ptr.at(i)).collect();
                self.res_create_resource(RT_MATRIX, 1, data);
            }
        }

        //
        // No scale data in old bundle games
        //
        for id in 1..self.res.types[RT_SCALE_TABLE as usize].size() {
            self.res_nuke_resource(RT_SCALE_TABLE, id as i32);
        }
    }
}

// ---------------------------------------------------------------------------
// object.cpp
// ---------------------------------------------------------------------------

impl Scumm {
    fn object_owner_at(&self, obj: i32) -> u8 {
        // The C++ indexes the table unchecked here.
        if obj < 0 {
            return 0;
        }
        self.object_owner_table.get(obj as usize).copied().unwrap_or(0)
    }

    pub fn add_object_to_inventory(&mut self, obj: u32, room: u32) {
        let size: u32;
        let ptr: Ptr;

        if self.where_is_object(obj as i32) == WIO_FLOBJECT {
            let idx = self.get_object_index(obj as i32);
            assert!(idx >= 0);
            let fl = self.objs[idx as usize].fl_object_index as i32;
            let base = self.get_resource_address(RT_FL_OBJECT, fl);
            assert!(base.is_some());
            ptr = Ptr::new(base.unwrap(), 8);
            size = read_be32(&ptr, 4);
        } else {
            let mut foir = FindObjectInRoom::default();
            self.find_object_in_room(&mut foir, FO_CODE_HEADER, obj, room);
            let obcd = foir.obcd.expect("addObjectToInventory: object not found in room");
            size = obcd.le16(0) as u32;
            ptr = obcd;
        }

        let slot = self.get_inventory_slot();
        self.inventory[slot as usize] = obj as u16;
        let data: Vec<u8> = (0..size as usize).map(|i| ptr.at(i)).collect();
        self.res_create_resource(RT_INVENTORY, slot, data);
    }

    pub fn get_inventory_slot(&self) -> i32 {
        for i in 0..self.num_inventory {
            if self.inventory[i as usize] == 0 {
                return i;
            }
        }
        panic!("Inventory full, {} max items", self.num_inventory);
    }

    pub fn find_inventory(&self, owner: i32, idx: i32) -> i32 {
        let mut count = 1;
        for i in 0..self.num_inventory {
            let obj = self.inventory[i as usize] as i32;
            if obj != 0 && self.get_owner(obj) == owner {
                let c = count;
                count += 1;
                if c == idx {
                    return obj;
                }
            }
        }
        0
    }

    pub fn get_inventory_count(&self, owner: i32) -> i32 {
        let mut count = 0;
        for i in 0..self.num_inventory {
            let obj = self.inventory[i as usize] as i32;
            if obj != 0 && self.get_owner(obj) == owner {
                count += 1;
            }
        }
        count
    }

    pub fn set_owner_of(&mut self, obj: i32, owner: i32) {
        // (_game.version >= 6) ? obj : 0
        let arg = 0;

        assert!(obj > 0);

        if owner == 0 {
            self.clear_owner_of(obj);

            // See the long FIXME in the C++: the check is performed only if
            // ss->number is small enough.
            if self.current_script != 0xFF {
                let cur = self.current_script as usize;
                if self.vm.slot[cur].where_ as i32 == WIO_INVENTORY {
                    let number = self.vm.slot[cur].number as i32;
                    if number < self.num_inventory && self.inventory[number as usize] as i32 == obj {
                        panic!("Odd setOwnerOf case #1: Please report to Fingolfin where you encountered this");
                    }
                    if number == obj {
                        panic!("Odd setOwnerOf case #2: Please report to Fingolfin where you encountered this");
                    }
                }
            }
        }

        self.put_owner(obj, owner);
        self.run_inventory_script(arg);
    }

    pub fn clear_owner_of(&mut self, obj: i32) {
        // Stop the associated object script code (else crashes might occurs)
        self.stop_object_script(obj);

        // If the object is "owned" by the current room, we scan the
        // object list and (only if it's a floating object) nuke it.
        if self.get_owner(obj) == self.of_owner_room as i32 {
            for i in 0..self.num_local_objects as usize {
                if self.objs[i].obj_nr as i32 == obj && self.objs[i].fl_object_index != 0 {
                    // Removing an flObject from a room means we can nuke it
                    let fl = self.objs[i].fl_object_index as i32;
                    self.res_nuke_resource(RT_FL_OBJECT, fl);
                    self.objs[i].obj_nr = 0;
                    self.objs[i].fl_object_index = 0;
                }
            }
        } else {
            // Alternatively, scan the inventory to see if the object is in there...
            for i in 0..self.num_inventory {
                if self.inventory[i as usize] as i32 == obj {
                    assert!(WIO_INVENTORY == self.where_is_object(obj));

                    // Found the object! Nuke it from the inventory.
                    self.res_nuke_resource(RT_INVENTORY, i);
                    self.inventory[i as usize] = 0;

                    // Verified from INDY3 disasm, the gaps were not being filled up before v4...
                    break;
                }
            }
        }
    }

    pub fn get_class(&self, obj: i32, cls: i32) -> bool {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        let mut cls = cls & 0x7F;
        assert_range(1, cls, 32, "class");

        // Translate the new (V5) object classes to the old classes
        // (for those which differ).
        cls = match cls {
            K_OBJECT_CLASS_UNTOUCHABLE => 24,
            K_OBJECT_CLASS_PLAYER => 23,
            K_OBJECT_CLASS_X_FLIP => 19,
            K_OBJECT_CLASS_Y_FLIP => 18,
            c => c,
        };

        (self.class_data[obj as usize] & (1u32 << (cls - 1))) != 0
    }

    pub fn put_class(&mut self, obj: i32, cls: i32, set: bool) {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        let mut cls = cls & 0x7F;
        assert_range(1, cls, 32, "class");

        // Translate the new (V5) object classes to the old classes
        // (for those which differ).
        cls = match cls {
            K_OBJECT_CLASS_UNTOUCHABLE => 24,
            K_OBJECT_CLASS_PLAYER => 23,
            K_OBJECT_CLASS_X_FLIP => 19,
            K_OBJECT_CLASS_Y_FLIP => 18,
            c => c,
        };

        if set {
            self.class_data[obj as usize] |= 1u32 << (cls - 1);
        } else {
            self.class_data[obj as usize] &= !(1u32 << (cls - 1));
        }

        if obj >= 1 && obj < self.num_actors as i32 {
            self.a_class_changed(obj as usize, cls, set);
        }
    }

    pub fn get_owner(&self, obj: i32) -> i32 {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        self.object_owner_table[obj as usize] as i32
    }

    pub fn put_owner(&mut self, obj: i32, owner: i32) {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        assert_range(0, owner, 0xFF, "owner");
        self.object_owner_table[obj as usize] = owner as u8;
    }

    pub fn get_state(&mut self, obj: i32) -> i32 {
        assert_range(0, obj, self.num_global_objects - 1, "object");

        // !_copyProtection (the copy protection is always disabled):
        //
        // I knew LucasArts sold cracked copies of the original Maniac Mansion,
        // at least as part of Day of the Tentacle. Apparently they also sold
        // cracked versions of the enhanced version. At least in Germany.
        //
        // This will keep the security door open at all times. I can only
        // assume that 182 and 193 each correspond to one particular side of
        // it. Fortunately this does not prevent frustrated players from
        // blowing up the mansion, should they feel the urge to.
        if obj == 182 || obj == 193 {
            self.object_state_table[obj as usize] |= K_OBJECT_STATE_INTRINSIC as u8;
        }

        self.object_state_table[obj as usize] as i32
    }

    pub fn put_state(&mut self, obj: i32, state: i32) {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        assert_range(0, state, 0xFF, "state");
        self.object_state_table[obj as usize] = state as u8;
    }

    pub fn get_object_room(&self, obj: i32) -> i32 {
        assert_range(0, obj, self.num_global_objects - 1, "object");
        // _objectRoomTable is null before V7.
        self.object_room_table[obj as usize] as i32
    }

    pub fn get_object_index(&self, object: i32) -> i32 {
        if object < 1 {
            return -1;
        }

        let mut i = self.num_local_objects - 1;
        while i > 0 {
            if self.objs[i as usize].obj_nr as i32 == object {
                return i;
            }
            i -= 1;
        }
        -1
    }

    pub fn where_is_object(&self, object: i32) -> i32 {
        if object >= self.num_global_objects {
            return WIO_NOT_FOUND;
        }

        if object < 1 {
            return WIO_NOT_FOUND;
        }

        if self.object_owner_table[object as usize] != self.of_owner_room {
            for i in 0..self.num_inventory {
                if self.inventory[i as usize] as i32 == object {
                    return WIO_INVENTORY;
                }
            }
            return WIO_NOT_FOUND;
        }

        let mut i = self.num_local_objects - 1;
        while i > 0 {
            if self.objs[i as usize].obj_nr as i32 == object {
                if self.objs[i as usize].fl_object_index != 0 {
                    return WIO_FLOBJECT;
                }
                return WIO_ROOM;
            }
            i -= 1;
        }

        WIO_NOT_FOUND
    }

    pub fn get_object_or_actor_width(&mut self, object: i32, width: &mut i32) -> i32 {
        if self.obj_is_actor(object) {
            let n = self.obj_to_actor(object);
            return match self.deref_actor_safe(n) {
                Some(act) if self.a_is_in_current_room(act) => {
                    *width = self.actors[act].width as i32;
                    0
                }
                _ => -1,
            };
        }

        match self.where_is_object(object) {
            WIO_NOT_FOUND => return -1,
            WIO_INVENTORY => {
                let owner = self.object_owner_table[object as usize] as i32;
                if self.obj_is_actor(owner) {
                    let act = owner as usize;
                    if self.a_is_in_current_room(act) {
                        *width = self.actors[act].width as i32;
                        return 0;
                    }
                }
                return -1;
            }
            _ => {}
        }
        self.get_object_width(object, width);
        0
    }

    pub fn get_object_or_actor_xy(&mut self, object: i32, x: &mut i32, y: &mut i32) -> i32 {
        if self.obj_is_actor(object) {
            let n = self.obj_to_actor(object);
            return match self.deref_actor_safe(n) {
                Some(act) if self.a_is_in_current_room(act) => {
                    let p = self.a_get_real_pos(act);
                    *x = p.x as i32;
                    *y = p.y as i32;
                    0
                }
                _ => -1,
            };
        }

        match self.where_is_object(object) {
            WIO_NOT_FOUND => return -1,
            WIO_INVENTORY => {
                let owner = self.object_owner_table[object as usize] as i32;
                if self.obj_is_actor(owner) {
                    let act = owner as usize;
                    if self.a_is_in_current_room(act) {
                        let p = self.a_get_real_pos(act);
                        *x = p.x as i32;
                        *y = p.y as i32;
                        return 0;
                    }
                }
                return -1;
            }
            _ => {}
        }
        self.get_object_xy_pos_xy(object, x, y);
        0
    }

    /// `getObjectWidth(object, width)`. As in the C++, the width is never
    /// actually written: `getObjectXYPos` does not touch it.
    pub fn get_object_width(&mut self, object: i32, width: &mut i32) {
        let (mut x, mut y, mut dir) = (0, 0, 0);
        self.get_object_xy_pos(object, &mut x, &mut y, &mut dir, width);
    }

    /// `getObjectXYPos(object, x, y)`
    pub fn get_object_xy_pos_xy(&mut self, object: i32, x: &mut i32, y: &mut i32) {
        let (mut dir, mut width) = (0, 0);
        self.get_object_xy_pos(object, x, y, &mut dir, &mut width);
    }

    /// `getObjectXYPos(object, x, y, dir)`
    pub fn get_object_xy_pos_dir(&mut self, object: i32, x: &mut i32, y: &mut i32, dir: &mut i32) {
        let mut width = 0;
        self.get_object_xy_pos(object, x, y, dir, &mut width);
    }

    /// `getObjectXYPos(object, x, y, dir, width)`: return the position of an
    /// object; X, Y and direction in angles.
    pub fn get_object_xy_pos(&mut self, object: i32, x: &mut i32, y: &mut i32, dir: &mut i32, _width: &mut i32) {
        let idx = self.get_object_index(object);
        assert!(idx >= 0);
        let od = self.objs[idx as usize];

        *x = od.walk_x as i32;
        *y = od.walk_y as i32;

        *x >>= V12_X_SHIFT;
        *y >>= V12_Y_SHIFT;

        *dir = old_dir_to_new_dir((od.actordir & 3) as i32);
    }

    pub fn get_dist(&self, x: i32, y: i32, x2: i32, y2: i32) -> i32 {
        let a = y.wrapping_sub(y2).wrapping_abs();
        let b = x.wrapping_sub(x2).wrapping_abs();
        a.max(b)
    }

    pub fn get_obj_act_to_obj_act_dist(&mut self, a: i32, b: i32) -> i32 {
        let (mut x, mut y, mut x2, mut y2) = (0, 0, 0, 0);
        let mut acta: Option<usize> = None;
        let mut actb: Option<usize> = None;

        if self.obj_is_actor(a) {
            let n = self.obj_to_actor(a);
            acta = self.deref_actor_safe(n);
        }

        if self.obj_is_actor(b) {
            let n = self.obj_to_actor(b);
            actb = self.deref_actor_safe(n);
        }

        if let (Some(ia), Some(ib)) = (acta, actb) {
            if self.a_get_room(ia) == self.a_get_room(ib) && self.a_get_room(ia) != 0 && !self.a_is_in_current_room(ia) {
                return 0;
            }
        }

        if self.get_object_or_actor_xy(a, &mut x, &mut y) == -1 {
            return 0xFF;
        }

        if self.get_object_or_actor_xy(b, &mut x2, &mut y2) == -1 {
            return 0xFF;
        }

        // Perform adjustXYToBeInBox() *only* if the first item is an
        // actor and the second is an object.
        if let (Some(ia), None) = (acta, actb) {
            let r = self.a_adjust_xy_to_be_in_box(ia, x2, y2);
            x2 = r.x as i32;
            y2 = r.y as i32;
        }

        // Now compute the distance between the two points
        self.get_dist(x, y, x2, y2)
    }

    pub fn find_object(&mut self, x: i32, y: i32) -> i32 {
        let mask = K_OBJECT_STATE_INTRINSIC as u8;

        for i in 1..self.num_local_objects as usize {
            if (self.objs[i].obj_nr < 1) || self.get_class(self.objs[i].obj_nr as i32, K_OBJECT_CLASS_UNTOUCHABLE) {
                continue;
            }

            if self.objs[i].state & K_OBJECT_STATE_UNTOUCHABLE as u8 != 0 {
                continue;
            }

            let mut b = i;
            loop {
                let a = self.objs[b].parentstate;
                b = self.objs[b].parent as usize;
                if b == 0 {
                    let o = &self.objs[i];
                    if o.x_pos as i32 <= x
                        && o.width as i32 + o.x_pos as i32 > x
                        && o.y_pos as i32 <= y
                        && o.height as i32 + o.y_pos as i32 > y
                    {
                        return o.obj_nr as i32;
                    }
                    break;
                }
                if (self.objs[b].state & mask) != a {
                    break;
                }
            }
        }

        0
    }

    pub fn draw_room_object(&mut self, i: i32, arg: i32) {
        let mask = K_OBJECT_STATE_INTRINSIC as u8;

        if i < 1 {
            return;
        }
        let mut od = self.objs[i as usize];
        if od.obj_nr < 1 || od.state == 0 {
            return;
        }

        loop {
            let a = od.parentstate;
            if od.parent == 0 {
                self.draw_object(i, arg);
                break;
            }
            od = self.objs[od.parent as usize];
            if (od.state & mask) != a {
                break;
            }
        }
    }

    pub fn draw_room_objects(&mut self, arg: i32) {
        let mask = K_OBJECT_STATE_INTRINSIC as u8;

        let mut i = self.num_local_objects - 1;
        while i > 0 {
            if self.objs[i as usize].obj_nr > 0 && (self.objs[i as usize].state & mask) != 0 {
                self.draw_room_object(i, arg);
            }
            i -= 1;
        }
    }

    pub fn draw_object(&mut self, obj: i32, scroll_type: i32) {
        if self.skip_draw_object {
            return;
        }

        let mut scroll_type = scroll_type;
        if self.bg_needs_redraw {
            scroll_type = 0;
        }

        if self.objs[obj as usize].obj_nr == 0 {
            return;
        }

        assert_range(0, self.objs[obj as usize].obj_nr as i32, self.num_global_objects - 1, "object");

        let xpos = self.objs[obj as usize].x_pos as i32 / 8;
        let ypos = self.objs[obj as usize].y_pos as i32;

        // In most cases we want to mask out the last three bits, though it is
        // possible that this has already been done by resetRoomObject().
        self.objs[obj as usize].height &= 0xFFF8;

        let od = self.objs[obj as usize];
        let width = od.width as i32 / 8;
        let height = od.height as i32;

        // Short circuit for objects which aren't visible at all.
        if width == 0 || xpos > self.screen_end_strip || xpos + width < self.screen_start_strip {
            return;
        }

        let obim = self.get_obim_from_object_data(&od);
        let state = self.get_state(od.obj_nr as i32);
        let obim = obim.expect("drawObject: no object image");
        let ptr = match self.get_object_image(&obim, state) {
            Some(p) => p,
            None => return,
        };

        let mut x: i32 = 0xFFFF;

        let mut numstrip = 0;
        for a in 0..width {
            let tmp = xpos + a;
            if tmp < self.screen_start_strip || self.screen_end_strip < tmp {
                continue;
            }
            if scroll_type > 0 && self.screen_start_strip + scroll_type <= tmp {
                continue;
            }
            if scroll_type < 0 && tmp <= self.screen_end_strip + scroll_type {
                continue;
            }
            self.set_gfx_usage_bit(tmp, USAGE_BIT_DIRTY);
            if tmp < x {
                x = tmp;
            }
            numstrip += 1;
        }

        if numstrip != 0 {
            let flags: u8 = od.flags | DB_OBJECT_MODE;

            self.gdi_draw_bitmap(&ptr, K_MAIN_VIRT_SCREEN, x, ypos, width * 8, height, x - xpos, numstrip, flags);
        }
    }

    pub fn clear_room_objects(&mut self) {
        // GF_SMALL_HEADER
        for i in 0..self.num_local_objects as usize {
            self.objs[i].obj_nr = 0;
        }
    }

    /// `ScummEngine_v3old::resetRoomObjects`
    pub fn reset_room_objects(&mut self) {
        let room = self.get_resource_address(RT_ROOM, self.room_resource);
        assert!(room.is_some());
        let room = Ptr::new(room.unwrap(), 0);

        if self.num_objects_in_room == 0 {
            return;
        }

        if self.num_objects_in_room > self.num_local_objects {
            panic!("More than {} objects in room {}", self.num_local_objects, self.room_resource);
        }

        let mut ptr = room.add(28);
        let n = self.num_objects_in_room as usize;

        for _ in 0..n {
            let slot = self.find_local_object_slot();
            let od = slot as usize;

            self.objs[od].obim_offset = ptr.le16(0) as u32;

            self.objs[od].obcd_offset = ptr.le16(2 * n) as u32;
            self.reset_room_object(od, &room);

            ptr = ptr.add(2);
        }
    }

    /// `ScummEngine_v4::resetRoomObject(od, room)`; `od` is the index into `objs`.
    pub fn reset_room_object(&mut self, od: usize, room: &Ptr) {
        // GF_OLD_BUNDLE: ptr = room + od->OBCDoffset - 2
        let base = (room.off + self.objs[od].obcd_offset as usize).wrapping_sub(2);
        let ptr = Ptr::new(room.data.clone(), base);
        let o = &mut self.objs[od];

        o.obj_nr = ptr.le16(6);

        o.x_pos = (ptr.at(9) as i32 * 8) as i16;
        o.y_pos = ((ptr.at(10) & 0x7F) as i32 * 8) as i16;

        o.parentstate = if ptr.at(10) & 0x80 != 0 { 1 } else { 0 };
        o.parentstate *= 8;

        o.width = ptr.at(11) as u16 * 8;

        o.parent = ptr.at(12);

        o.walk_x = (ptr.at(13) as i32 * 8) as i16;
        o.walk_y = ((ptr.at(14) & 0x1f) as i32 * 8) as i16;
        o.actordir = ptr.at(15) & 7;
        o.height = (ptr.at(15) & 0xf8) as u16;
    }

    pub fn update_object_states(&mut self) {
        for i in 1..self.num_local_objects as usize {
            if self.objs[i].obj_nr > 0 {
                let state = self.get_state(self.objs[i].obj_nr as i32);
                self.objs[i].state = state as u8;
            }
        }
    }

    pub fn process_draw_que(&mut self) {
        for i in 0..self.draw_object_que_nr {
            let j = self.draw_object_que[i as usize] as i32;
            if j != 0 {
                self.draw_object(j, 0);
            }
        }
        self.draw_object_que_nr = 0;
    }

    pub fn add_object_to_draw_que(&mut self, object: i32) {
        if self.draw_object_que_nr as u32 >= self.draw_object_que.len() as u32 {
            panic!("Draw Object Que overflow");
        }
        self.draw_object_que[self.draw_object_que_nr as usize] = object as u8;
        self.draw_object_que_nr += 1;
    }

    pub fn remove_object_from_draw_que(&mut self, object: i32) {
        if self.draw_object_que_nr <= 0 {
            return;
        }

        for i in 0..self.draw_object_que_nr as usize {
            if self.draw_object_que[i] as i32 == object {
                self.draw_object_que[i] = 0;
            }
        }
    }

    pub fn clear_draw_object_queue(&mut self) {
        self.draw_object_que_nr = 0;
    }

    pub fn clear_draw_queues(&mut self) {
        self.clear_draw_object_queue();
    }

    /// Mark the rectangle covered by the given object as dirty, thus eventually
    /// ensuring a redraw of that area. This function is typically invoked when an
    /// object gets removed from the current room, or when its state changed.
    pub fn mark_object_rect_as_dirty(&mut self, obj: i32) {
        // (_V0Delay counters: V0 only.)
        for i in 1..self.num_local_objects as usize {
            if self.objs[i].obj_nr == obj as u16 {
                if self.objs[i].width != 0 {
                    let min_strip = self.screen_start_strip.max(self.objs[i].x_pos as i32 / 8);
                    let max_strip =
                        (self.screen_end_strip + 1).min(self.objs[i].x_pos as i32 / 8 + self.objs[i].width as i32 / 8);
                    let mut strip = min_strip;
                    while strip < max_strip {
                        self.set_gfx_usage_bit(strip, USAGE_BIT_DIRTY);
                        strip += 1;
                    }
                }
                self.bg_needs_redraw = true;
                return;
            }
        }
    }

    pub fn get_obj_or_actor_name(&mut self, obj: i32) -> Option<Ptr> {
        if self.obj_is_actor(obj) {
            let n = self.obj_to_actor(obj);
            if n < 0 || n as usize >= self.actors.len() {
                panic!("Actor {} out of range in getObjOrActorName", n);
            }
            return self.a_get_actor_name(n as usize);
        }

        for i in 0..self.num_new_names {
            if self.new_names[i as usize] as i32 == obj {
                return self.get_resource_address(RT_OBJECT_NAME, i).map(|d| Ptr::new(d, 0));
            }
        }

        let objptr = self.get_obcd_from_object(obj)?;

        // GF_SMALL_HEADER, version <= 2
        let offset: u8 = objptr.at(14);

        Some(objptr.add(offset as usize))
    }

    pub fn set_object_name(&mut self, obj: i32) {
        if self.obj_is_actor(obj) {
            panic!("Can't set actor {} name with new-name-of", obj);
        }

        for i in 0..self.num_new_names {
            if self.new_names[i as usize] as i32 == obj {
                self.res_nuke_resource(RT_OBJECT_NAME, i);
                self.new_names[i as usize] = 0;
                break;
            }
        }

        for i in 0..self.num_new_names {
            if self.new_names[i as usize] == 0 {
                self.load_ptr_to_resource(RT_OBJECT_NAME, i, None);
                self.new_names[i as usize] = obj as u16;
                self.run_inventory_script(0);
                return;
            }
        }

        panic!("New name of {} overflows name table (max = {})", obj, self.num_new_names);
    }

    pub fn get_obcd_offs(&self, object: i32) -> u32 {
        if self.object_owner_at(object) != self.of_owner_room {
            return 0;
        }

        let mut i = self.num_local_objects - 1;
        while i > 0 {
            if self.objs[i as usize].obj_nr as i32 == object {
                if self.objs[i as usize].fl_object_index != 0 {
                    return 8;
                }
                return self.objs[i as usize].obcd_offset;
            }
            i -= 1;
        }
        0
    }

    /// `getOBCDFromObject(obj)`; the `v0CheckInventory` argument only matters in V0.
    pub fn get_obcd_from_object(&mut self, obj: i32) -> Option<Ptr> {
        if self.object_owner_at(obj) != self.of_owner_room {
            for i in 0..self.num_inventory {
                if self.inventory[i as usize] as i32 == obj {
                    return self.get_resource_address(RT_INVENTORY, i).map(|d| Ptr::new(d, 0));
                }
            }
        } else {
            let mut i = self.num_local_objects - 1;
            while i > 0 {
                if self.objs[i as usize].obj_nr as i32 == obj {
                    let ptr = if self.objs[i as usize].fl_object_index != 0 {
                        assert!(self.objs[i as usize].obcd_offset == 8);
                        let fl = self.objs[i as usize].fl_object_index as i32;
                        self.get_resource_address(RT_FL_OBJECT, fl)
                    } else {
                        self.get_resource_address(RT_ROOM, self.room_resource)
                    };
                    assert!(ptr.is_some());
                    return Some(Ptr::new(ptr.unwrap(), self.objs[i as usize].obcd_offset as usize));
                }
                i -= 1;
            }
        }
        None
    }

    pub fn get_obim_from_object_data(&mut self, od: &ObjectData) -> Option<Ptr> {
        if od.fl_object_index != 0 {
            let ptr = self.get_resource_address(RT_FL_OBJECT, od.fl_object_index as i32).map(|d| Ptr::new(d, 0));
            self.find_resource(mktag(b'O', b'B', b'I', b'M'), ptr.as_ref())
        } else {
            self.get_resource_address(RT_ROOM, self.room_resource)
                .map(|d| Ptr::new(d, od.obim_offset as usize))
        }
    }

    /// `getObjectImage(ptr, state)`: in old bundle games the image is at the
    /// pointer itself.
    pub fn get_object_image(&mut self, ptr: &Ptr, _state: i32) -> Option<Ptr> {
        Some(ptr.clone())
    }

    /// `getObjectIdFromOBIM` (small header layout).
    pub fn get_object_id_from_obim(&mut self, obim: &Ptr) -> i32 {
        obim.le16(6) as i32
    }

    pub fn find_object_in_room(&mut self, fo: &mut FindObjectInRoom, find_what: u8, id: u32, room: u32) {
        let mut id2 = self.get_object_index(id as i32);
        if (find_what & FO_CHECK_ALREADY_LOADED) != 0 && id2 != -1 {
            panic!("findObjectInRoom: foCheckAlreadyLoaded needs version >= 6");
        }

        let roomptr = match self.get_resource_address(RT_ROOM, room as i32) {
            Some(d) => Ptr::new(d, 0),
            None => panic!("findObjectInRoom: failed getting roomptr to {}", room),
        };
        fo.roomptr = Some(roomptr.clone());

        // GF_OLD_BUNDLE
        let numobj = roomptr.at(20) as i32;

        if numobj == 0 {
            panic!("findObjectInRoom: No object found in room {}", room);
        }
        if numobj > self.num_local_objects {
            panic!(
                "findObjectInRoom: More ({}) than {} objects in room {}",
                numobj, self.num_local_objects, room
            );
        }

        let mut searchptr = roomptr.add(28);

        for _ in 0..numobj {
            let obimptr = roomptr.add(searchptr.le16(0) as usize);
            let obcdptr = roomptr.add(searchptr.le16(2 * numobj as usize) as usize);
            id2 = obcdptr.le16(4) as i32;

            if id2 == (id as u16) as i32 {
                if (find_what & FO_CODE_HEADER) != 0 {
                    // We assume that the code header starts at a fixed offset.
                    // A bit hackish, but works reasonably well.
                    fo.cdhd = Some(obcdptr.add(10));
                    fo.obcd = Some(obcdptr);
                }
                if (find_what & FO_IMAGE_HEADER) != 0 {
                    fo.obim = Some(obimptr);
                }
                break;
            }
            searchptr = searchptr.add(2);
        }
    }

    pub fn obj_is_actor(&self, obj: i32) -> bool {
        obj < self.num_actors as i32
    }

    pub fn obj_to_actor(&self, obj: i32) -> i32 {
        obj
    }

    pub fn actor_to_obj(&self, actor: i32) -> i32 {
        actor
    }

    fn deref_actor_checked(&self, n: i32, errmsg: &str) -> usize {
        if n < 0 || n as usize >= self.actors.len() {
            panic!("Actor {} out of range in {}", n, errmsg);
        }
        n as usize
    }

    pub fn get_obj_x(&mut self, obj: i32) -> i32 {
        if obj < 1 {
            return 0; /* fix for indy4's map */
        }

        if self.obj_is_actor(obj) {
            let n = self.deref_actor_checked(self.obj_to_actor(obj), "getObjX");
            self.a_get_real_pos(n).x as i32
        } else {
            if self.where_is_object(obj) == WIO_NOT_FOUND {
                return -1;
            }
            let (mut x, mut y) = (0, 0);
            if self.get_object_or_actor_xy(obj, &mut x, &mut y) == -1 {
                return -1;
            }
            x
        }
    }

    pub fn get_obj_y(&mut self, obj: i32) -> i32 {
        if obj < 1 {
            return 0; /* fix for indy4's map */
        }

        if self.obj_is_actor(obj) {
            let n = self.deref_actor_checked(self.obj_to_actor(obj), "getObjY");
            self.a_get_real_pos(n).y as i32
        } else {
            if self.where_is_object(obj) == WIO_NOT_FOUND {
                return -1;
            }
            let (mut x, mut y) = (0, 0);
            if self.get_object_or_actor_xy(obj, &mut x, &mut y) == -1 {
                return -1;
            }
            y
        }
    }

    pub fn get_obj_old_dir(&mut self, obj: i32) -> i32 {
        new_dir_to_old_dir(self.get_obj_new_dir(obj))
    }

    pub fn get_obj_new_dir(&mut self, obj: i32) -> i32 {
        let mut dir = 0;
        if self.obj_is_actor(obj) {
            let n = self.deref_actor_checked(self.obj_to_actor(obj), "getObjNewDir");
            dir = self.a_get_facing(n);
        } else {
            let (mut x, mut y) = (0, 0);
            self.get_object_xy_pos_dir(obj, &mut x, &mut y, &mut dir);
        }
        dir
    }

    pub fn set_object_state(&mut self, obj: i32, state: i32, x: i32, y: i32) {
        let i = self.get_object_index(obj);
        if i == -1 {
            return;
        }

        if x != -1 && x != 0x7FFFFFFF {
            self.objs[i as usize].x_pos = x.wrapping_mul(8) as i16;
            self.objs[i as usize].y_pos = y.wrapping_mul(8) as i16;
        }

        self.add_object_to_draw_que(i);
        self.put_state(obj, state);
    }

    pub fn nuke_fl_objects(&mut self, min: i32, max: i32) {
        // for (i = (_numLocalObjects-1), od = _objs; --i >= 0; od++)
        let mut i = self.num_local_objects - 1;
        let mut od = 0usize;
        loop {
            i -= 1;
            if i < 0 {
                break;
            }
            let o = self.objs[od];
            if o.fl_object_index != 0 && o.obj_nr as i32 >= min && o.obj_nr as i32 <= max {
                self.res_nuke_resource(RT_FL_OBJECT, o.fl_object_index as i32);
                self.objs[od].obj_nr = 0;
                self.objs[od].fl_object_index = 0;
            }
            od += 1;
        }
    }

    pub fn find_local_object_slot(&mut self) -> i32 {
        for i in 1..self.num_local_objects {
            if self.objs[i as usize].obj_nr == 0 {
                self.objs[i as usize] = ObjectData::default();
                return i;
            }
        }

        -1
    }

    pub fn find_fl_object_slot(&mut self) -> i32 {
        for i in 1..self.num_fl_object {
            if self.res.types[RT_FL_OBJECT as usize][i as usize].address.is_none() {
                return i;
            }
        }
        panic!("findFlObjectSlot: Out of FLObject slots");
    }

    /// `loadFlObject`. No V2 opcode calls this, and the code assumes the
    /// big-endian chunk headers of newer games; ported literally.
    pub fn load_fl_object(&mut self, object: u32, room: u32) {
        // Don't load an already loaded object
        if self.get_object_index(object as i32) != -1 {
            return;
        }

        // Locate the object in the room resource
        let mut foir = FindObjectInRoom::default();
        self.find_object_in_room(&mut foir, FO_IMAGE_HEADER | FO_CODE_HEADER, object, room);
        let obcd = foir.obcd.expect("loadFlObject: object code not found");
        let obim = foir.obim.expect("loadFlObject: object image not found");

        // Add an entry for the new floating object in the local object table
        let objslot = self.find_local_object_slot();
        if objslot == -1 {
            panic!("loadFlObject: Local Object Table overflow");
        }
        let od = objslot as usize;

        // Setup sizes
        let obcd_size = read_be32(&obcd, 4);
        self.objs[od].obcd_offset = 8;
        self.objs[od].obim_offset = obcd_size.wrapping_add(8);
        let obim_size = read_be32(&obim, 4);
        let flob_size = obcd_size.wrapping_add(obim_size).wrapping_add(8);

        // Lock room/roomScripts for the given room. They contains the OBCD/OBIM
        // data, and a call to createResource might expire them, hence we lock them.
        let is_room_locked = self.res_is_locked(RT_ROOM, room as i32);
        if !is_room_locked {
            self.res_lock(RT_ROOM, room as i32);
        }

        // Allocate slot & memory for floating object
        let slot = self.find_fl_object_slot();

        // Copy object code + object image to floating object
        let mut flob = vec![0u8; flob_size as usize];
        // WRITE_UINT32 stores in host (little endian) byte order.
        let tag = mktag(b'F', b'L', b'O', b'B').to_le_bytes();
        for (i, b) in tag.iter().enumerate() {
            if i < flob.len() {
                flob[i] = *b;
            }
        }
        let be = flob_size.to_be_bytes();
        for (i, b) in be.iter().enumerate() {
            if 4 + i < flob.len() {
                flob[4 + i] = *b;
            }
        }
        for i in 0..obcd_size as usize {
            if 8 + i < flob.len() {
                flob[8 + i] = obcd.at(i);
            }
        }
        for i in 0..obim_size as usize {
            let at = 8 + obcd_size as usize + i;
            if at < flob.len() {
                flob[at] = obim.at(i);
            }
        }
        self.res_create_resource(RT_FL_OBJECT, slot, flob);

        // Unlock room/roomScripts
        if !is_room_locked {
            self.res_unlock(RT_ROOM, room as i32);
        }

        // Setup local object flags
        let flob_ptr = Ptr::new(
            self.res.types[RT_FL_OBJECT as usize][slot as usize].address.clone().expect("loadFlObject: flob"),
            0,
        );
        self.reset_room_object(od, &flob_ptr);

        self.objs[od].fl_object_index = slot as u8;
    }
}
