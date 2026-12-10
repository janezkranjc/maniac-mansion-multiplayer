//! Small shared types every module of the port uses.

use std::rc::Rc;

/// Resource types (ScummVM's `ResType`).
pub const RT_ROOM: i32 = 1;
pub const RT_SCRIPT: i32 = 2;
pub const RT_COSTUME: i32 = 3;
pub const RT_SOUND: i32 = 4;
pub const RT_INVENTORY: i32 = 5;
pub const RT_CHARSET: i32 = 6;
pub const RT_STRING: i32 = 7;
pub const RT_VERB: i32 = 8;
pub const RT_ACTOR_NAME: i32 = 9;
pub const RT_BUFFER: i32 = 10;
pub const RT_SCALE_TABLE: i32 = 11;
pub const RT_TEMP: i32 = 12;
pub const RT_FL_OBJECT: i32 = 13;
pub const RT_MATRIX: i32 = 14;
pub const RT_BOX: i32 = 15;
pub const RT_OBJECT_NAME: i32 = 16;
pub const RT_ROOM_SCRIPTS: i32 = 17;
pub const RT_ROOM_IMAGE: i32 = 18;
pub const RT_IMAGE: i32 = 19;
pub const RT_LAST: i32 = 21;

/// The data of one resource. Shared and immutable; to change a resource,
/// build a new `Vec` and store it with `res_set_data`.
pub type ResData = Rc<Vec<u8>>;

/// What the C++ code has as a `byte *` into a resource: the resource and an
/// offset into it. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Ptr {
    pub data: ResData,
    pub off: usize,
}

impl Ptr {
    pub fn new(data: ResData, off: usize) -> Ptr {
        Ptr { data, off }
    }
    /// `ptr + n`
    pub fn add(&self, n: usize) -> Ptr {
        Ptr { data: self.data.clone(), off: self.off + n }
    }
    /// `ptr[i]`; bytes past the end read as 0, as a stray C read mostly would.
    pub fn at(&self, i: usize) -> u8 {
        self.data.get(self.off + i).copied().unwrap_or(0)
    }
    /// `READ_LE_UINT16(ptr + i)`
    pub fn le16(&self, i: usize) -> u16 {
        self.at(i) as u16 | (self.at(i + 1) as u16) << 8
    }
    /// `READ_LE_UINT32(ptr + i)`
    pub fn le32(&self, i: usize) -> u32 {
        self.le16(i) as u32 | (self.le16(i + 2) as u32) << 16
    }
    /// Everything from the pointer to the end of the resource.
    pub fn rest(&self) -> &[u8] {
        if self.off >= self.data.len() { &[] } else { &self.data[self.off..] }
    }
}

pub fn read_le16(d: &[u8], i: usize) -> u16 {
    d.get(i).copied().unwrap_or(0) as u16 | (d.get(i + 1).copied().unwrap_or(0) as u16) << 8
}

pub fn read_le32(d: &[u8], i: usize) -> u32 {
    read_le16(d, i) as u32 | (read_le16(d, i + 2) as u32) << 16
}

/// `Common::Point`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i16,
    pub y: i16,
}

impl Point {
    pub fn new(x: i16, y: i16) -> Point {
        Point { x, y }
    }
    /// `Common::Point::sqrDist`
    pub fn sqr_dist(&self, p: Point) -> u32 {
        let dx = (self.x as i32 - p.x as i32).unsigned_abs();
        let dy = (self.y as i32 - p.y as i32).unsigned_abs();
        if dx >= 0x1000 || dy >= 0x1000 {
            return 0xFF_FFFF;
        }
        dx * dx + dy * dy
    }
}

/// `Common::Rect`: right and bottom are exclusive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub top: i16,
    pub left: i16,
    pub bottom: i16,
    pub right: i16,
}

impl Rect {
    /// Note the argument order, as in `Common::Rect(x1, y1, x2, y2)`.
    pub fn new(left: i16, top: i16, right: i16, bottom: i16) -> Rect {
        Rect { top, left, bottom, right }
    }
    pub fn width(&self) -> i16 {
        self.right - self.left
    }
    pub fn height(&self) -> i16 {
        self.bottom - self.top
    }
    pub fn contains(&self, x: i16, y: i16) -> bool {
        self.left <= x && x < self.right && self.top <= y && y < self.bottom
    }
    pub fn intersects(&self, r: &Rect) -> bool {
        self.left < r.right && r.left < self.right && self.top < r.bottom && r.top < self.bottom
    }
    pub fn is_valid_rect(&self) -> bool {
        self.left <= self.right && self.top <= self.bottom
    }
    pub fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
    /// `Common::Rect::clip(const Rect &)`
    pub fn clip(&mut self, r: &Rect) {
        if self.top < r.top { self.top = r.top } else if self.top > r.bottom { self.top = r.bottom }
        if self.left < r.left { self.left = r.left } else if self.left > r.right { self.left = r.right }
        if self.bottom > r.bottom { self.bottom = r.bottom } else if self.bottom < r.top { self.bottom = r.top }
        if self.right > r.right { self.right = r.right } else if self.right < r.left { self.right = r.left }
    }
    /// `Common::Rect::extend`
    pub fn extend(&mut self, r: &Rect) {
        self.left = self.left.min(r.left);
        self.right = self.right.max(r.right);
        self.top = self.top.min(r.top);
        self.bottom = self.bottom.max(r.bottom);
    }
}
