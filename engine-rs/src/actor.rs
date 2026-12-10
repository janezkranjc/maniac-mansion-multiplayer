//! Port of `actor.cpp`, `actor.h`, `boxes.cpp`, `boxes.h` for Maniac Mansion v2 (DOS).
//!
//! Every `Actor` method is a method of `Scumm` named `a_<name>` that takes the
//! index of the actor in `self.actors`. The actor's own number (`_number`) is
//! always read from the `number` field, never taken from the index, because
//! the multiplayer host keeps extra figures past `_numActors`.

use crate::*;
use std::rc::Rc;

// actor.h
const CHORE_REDIRECT_INIT: i32 = 56;
const CHORE_REDIRECT_WALK: i32 = 57;
const CHORE_REDIRECT_STAND: i32 = 58;
const CHORE_REDIRECT_START_TALK: i32 = 59;
const CHORE_REDIRECT_STOP_TALK: i32 = 60;
const CHORE_FACE_DIR: i32 = 62;

const V12_X_MULTIPLIER: i32 = 8;
const V12_Y_MULTIPLIER: i32 = 2;

const MF_NEW_LEG: u8 = 1;
const MF_IN_LEG: u8 = 2;
const MF_TURN: u8 = 4;
const MF_LAST_LEG: u8 = 8;

const K_OLD_INVALID_BOX: u8 = 255;
/// `Actor::kInvalidBox`: `kOldInvalidBox` for a `GF_SMALL_HEADER` game.
const K_INVALID_BOX: u8 = K_OLD_INVALID_BOX;

// boxes.h
const SIZEOF_BOX_V2: usize = 8;
const K_BOX_PLAYER_ONLY: i32 = 0x20;
const K_BOX_LOCKED: i32 = 0x40;
const K_BOX_INVISIBLE: i32 = 0x80;

// Offsets in the v2 walkbox record (`Box::v2` in boxes.cpp).
const BOX_V2_UY: usize = 0;
const BOX_V2_LY: usize = 1;
const BOX_V2_ULX: usize = 2;
const BOX_V2_URX: usize = 3;
const BOX_V2_LLX: usize = 4;
const BOX_V2_LRX: usize = 5;
const BOX_V2_MASK: usize = 6;
const BOX_V2_FLAGS: usize = 7;

// object.h
const K_OBJECT_CLASS_NEVER_CLIP: i32 = 20;
const K_OBJECT_CLASS_ALWAYS_CLIP: i32 = 21;
const K_OBJECT_CLASS_IGNORE_BOXES: i32 = 22;
const K_OBJECT_CLASS_UNTOUCHABLE: i32 = 32;

// usage_bits.h
const USAGE_BIT_DIRTY: i32 = 96;
const USAGE_BIT_RESTORED: i32 = 95;

const K_MAIN_VIRT_SCREEN: usize = 0;
const NUM_SCRIPT_LOCAL: usize = 25;
const DIGI_SND_MODE_EMPTY: u8 = 0;

#[derive(Clone, Debug)]
pub struct CostumeData {
    pub anim_type: [u8; 16],
    pub anim_counter: u16,
    pub sound_counter: u8,
    pub sound_pos: u8,
    pub stopped: u16,
    pub curpos: [u16; 16],
    pub start: [u16; 16],
    pub end: [u16; 16],
    pub frame: [u16; 16],
}

impl CostumeData {
    pub fn new() -> CostumeData {
        CostumeData {
            anim_type: [0; 16],
            anim_counter: 0,
            sound_counter: 0,
            sound_pos: 0,
            stopped: 0,
            curpos: [0xFFFF; 16],
            start: [0xFFFF; 16],
            end: [0xFFFF; 16],
            frame: [0xFFFF; 16],
        }
    }

    pub fn reset(&mut self) {
        self.anim_counter = 0;
        self.sound_counter = 0;
        self.sound_pos = 0;
        self.stopped = 0;
        self.anim_type = [0; 16];
        self.curpos = [0xFFFF; 16];
        self.start = [0xFFFF; 16];
        self.end = [0xFFFF; 16];
        self.frame = [0xFFFF; 16];
    }
}

/// Result type of AdjustBox functions
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdjustBoxResult {
    pub x: i16,
    pub y: i16,
    pub box_: u8,
}

/// Box coordinates
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoxCoords {
    pub ul: Point,
    pub ur: Point,
    pub ll: Point,
    pub lr: Point,
}

#[derive(Clone, Debug, Default)]
pub struct ActorWalkData {
    /// Final destination point
    pub dest: Point,
    /// Final destination box
    pub destbox: u8,
    /// Final destination, direction to face at
    pub destdir: i16,
    /// Last position
    pub cur: Point,
    /// Last box
    pub curbox: u8,
    /// Next position on our way to the destination
    pub next: Point,
    pub point3: Point,
    pub delta_x_factor: i32,
    pub delta_y_factor: i32,
    pub xfrac: u16,
    pub yfrac: u16,
    pub x_add: u16,
    pub y_add: u16,
    pub facing: i16,
}

impl ActorWalkData {
    pub fn reset(&mut self) {
        *self = ActorWalkData::default();
    }
}

/// `Actor`, `Actor_v3` and `Actor_v2` in one.
#[derive(Clone, Debug)]
pub struct Actor {
    /// The position of the actor inside the virtual screen.
    pub pos: Point,
    pub top: i32,
    pub bottom: i32,
    pub width: u32,
    pub number: u8,
    pub costume: u16,
    pub room: u8,

    pub talk_color: u8,
    pub talk_frequency: i32,
    pub talk_pan: u8,
    pub talk_volume: u8,
    pub boxscale: u16,
    pub scalex: u8,
    pub scaley: u8,
    pub charset: u8,
    pub moving: u8,
    pub ignore_boxes: bool,
    pub force_clip: u8,
    pub last_valid_x: u16,
    pub last_valid_y: u16,

    pub init_frame: u8,
    pub walk_frame: u8,
    pub stand_frame: u8,
    pub talk_start_frame: u8,
    pub talk_stop_frame: u8,

    pub need_redraw: bool,
    pub need_bg_reset: bool,
    pub visible: bool,
    pub shadow_mode: u8,
    pub flip: bool,
    pub frame: u8,
    pub walkbox: u8,
    pub talk_pos_x: i16,
    pub talk_pos_y: i16,
    pub talk_script: u16,
    pub walk_script: u16,
    pub ignore_turns: bool,
    pub draw_to_back_buf: bool,
    pub layer: i32,
    pub sound: [u16; 32],
    pub cost: CostumeData,

    pub palette: [u16; 256],
    pub elevation: i32,
    pub facing: u16,
    pub target_facing: u16,
    pub speedx: u32,
    pub speedy: u32,
    pub anim_progress: u8,
    pub anim_speed: u8,
    pub costume_needs_init: bool,
    pub walkdata: ActorWalkData,
    pub anim_variable: [i16; 27],

    // Actor_v3
    pub step_threshold: u32,
    pub step_x: u32,
    pub facing_xy_ratio: i32,
}

impl Actor {
    /// `Actor_v2(scumm, id)`. As in the C++, `a_init_actor(n, -1)` still has to be called.
    pub fn new(number: i32) -> Actor {
        Actor {
            pos: Point::default(),
            top: 0,
            bottom: 0,
            width: 0,
            number: number as u8,
            costume: 0,
            room: 0,
            talk_color: 0,
            talk_frequency: 0,
            talk_pan: 0,
            talk_volume: 0,
            boxscale: 0,
            scalex: 0,
            scaley: 0,
            charset: 0,
            moving: 0,
            ignore_boxes: false,
            force_clip: 0,
            last_valid_x: 0,
            last_valid_y: 0,
            init_frame: 0,
            walk_frame: 0,
            stand_frame: 0,
            talk_start_frame: 0,
            talk_stop_frame: 0,
            need_redraw: false,
            need_bg_reset: false,
            visible: false,
            shadow_mode: 0,
            flip: false,
            frame: 0,
            walkbox: 0,
            talk_pos_x: 0,
            talk_pos_y: 0,
            talk_script: 0,
            walk_script: 0,
            ignore_turns: false,
            draw_to_back_buf: false,
            layer: 0,
            sound: [0; 32],
            cost: CostumeData::new(),
            palette: [0; 256],
            elevation: 0,
            facing: 0,
            target_facing: 0,
            speedx: 0,
            speedy: 0,
            anim_progress: 0,
            anim_speed: 0,
            costume_needs_init: false,
            walkdata: ActorWalkData::default(),
            anim_variable: [0; 27],
            step_threshold: 0,
            step_x: 1,
            // `scumm->_game.version == 3 ? 3 : 1`
            facing_xy_ratio: 1,
        }
    }
}

pub fn get_angle_from_pos(x: i32, y: i32) -> i32 {
    if y.wrapping_abs().wrapping_mul(2) < x.wrapping_abs() {
        if x > 0 {
            return 90;
        }
        270
    } else {
        if y > 0 {
            return 180;
        }
        0
    }
}

fn compare_slope(p1: Point, p2: Point, p3: Point) -> bool {
    let (p1x, p1y) = (p1.x as i32, p1.y as i32);
    let (p2x, p2y) = (p2.x as i32, p2.y as i32);
    let (p3x, p3y) = (p3.x as i32, p3.y as i32);
    (p2y - p1y).wrapping_mul(p3x - p1x) <= (p3y - p1y).wrapping_mul(p2x - p1x)
}

/// Find the point on a line segment which is closest to a given point.
fn closest_pt_on_line(line_start: Point, line_end: Point, p: Point) -> Point {
    let mut result = Point::default();

    let lsx = line_start.x as i32;
    let lsy = line_start.y as i32;
    let px = p.x as i32;
    let py = p.y as i32;

    let lxdiff: i32 = line_end.x as i32 - lsx;
    let lydiff: i32 = line_end.y as i32 - lsy;

    if line_end.x == line_start.x {
        // Vertical line?
        result.x = line_start.x;
        result.y = p.y;
    } else if line_end.y == line_start.y {
        // Horizontal line?
        result.x = p.x;
        result.y = line_start.y;
    } else {
        let dist: i32 = lxdiff.wrapping_mul(lxdiff).wrapping_add(lydiff.wrapping_mul(lydiff));
        let a: i32;
        let b: i32;
        let c: i32;
        if lxdiff.abs() > lydiff.abs() {
            a = lsx.wrapping_mul(lydiff) / lxdiff;
            b = px.wrapping_mul(lxdiff) / lydiff;

            c = (a.wrapping_add(b) - lsy + py).wrapping_mul(lydiff).wrapping_mul(lxdiff).wrapping_div(dist);

            result.x = c as i16;
            result.y = ((c.wrapping_mul(lydiff) / lxdiff).wrapping_sub(a).wrapping_add(lsy)) as i16;
        } else {
            a = lsy.wrapping_mul(lxdiff) / lydiff;
            b = py.wrapping_mul(lydiff) / lxdiff;

            c = (a.wrapping_add(b) - lsx + px).wrapping_mul(lydiff).wrapping_mul(lxdiff).wrapping_div(dist);

            result.x = ((c.wrapping_mul(lxdiff) / lydiff).wrapping_sub(a).wrapping_add(lsx)) as i16;
            result.y = c as i16;
        }
    }

    if lydiff.abs() < lxdiff.abs() {
        if lxdiff > 0 {
            if result.x < line_start.x {
                result = line_start;
            } else if result.x > line_end.x {
                result = line_end;
            }
        } else {
            if result.x > line_start.x {
                result = line_start;
            } else if result.x < line_end.x {
                result = line_end;
            }
        }
    } else {
        if lydiff > 0 {
            if result.y < line_start.y {
                result = line_start;
            } else if result.y > line_end.y {
                result = line_end;
            }
        } else {
            if result.y > line_start.y {
                result = line_start;
            } else if result.y < line_end.y {
                result = line_end;
            }
        }
    }

    result
}

/// `getClosestPtOnBox`. As in the C++, `out_x`/`out_y` are left alone when no
/// side is nearer than 0xFFFFFF.
pub fn get_closest_pt_on_box(box_: &BoxCoords, x: i32, y: i32, out_x: &mut i16, out_y: &mut i16) -> i32 {
    let p = Point::new(x as i16, y as i16);
    let mut tmp: Point;
    let mut dist: u32;
    let mut bestdist: u32 = 0xFFFFFF;

    tmp = closest_pt_on_line(box_.ul, box_.ur, p);
    dist = p.sqr_dist(tmp);
    if dist < bestdist {
        bestdist = dist;
        *out_x = tmp.x;
        *out_y = tmp.y;
    }

    tmp = closest_pt_on_line(box_.ur, box_.lr, p);
    dist = p.sqr_dist(tmp);
    if dist < bestdist {
        bestdist = dist;
        *out_x = tmp.x;
        *out_y = tmp.y;
    }

    tmp = closest_pt_on_line(box_.lr, box_.ll, p);
    dist = p.sqr_dist(tmp);
    if dist < bestdist {
        bestdist = dist;
        *out_x = tmp.x;
        *out_y = tmp.y;
    }

    tmp = closest_pt_on_line(box_.ll, box_.ul, p);
    dist = p.sqr_dist(tmp);
    if dist < bestdist {
        bestdist = dist;
        *out_x = tmp.x;
        *out_y = tmp.y;
    }

    bestdist as i32
}

// ---------------------------------------------------------------------------
// Actor (as Actor_v2)
// ---------------------------------------------------------------------------

impl Scumm {
    /// `Actor_v2::initActor`
    pub fn a_init_actor(&mut self, n: usize, mode: i32) {
        // Actor_v3::initActor
        if mode == -1 {
            self.actors[n].step_x = 1;
            self.actors[n].step_threshold = 0;
        }

        // Actor::initActor
        if mode == -1 {
            let a = &mut self.actors[n];
            a.top = 0;
            a.bottom = 0;
            a.need_redraw = false;
            a.need_bg_reset = false;
            a.costume_needs_init = false;
            a.visible = false;
            a.flip = false;
            a.speedx = 8;
            a.speedy = 2;
            a.frame = 0;
            a.walkbox = 0;
            a.anim_progress = 0;
            a.draw_to_back_buf = false;
            a.anim_variable = [0; 27];
            a.palette = [0; 256];
            a.sound = [0; 32];
            a.cost.reset();
            a.walkdata.reset();
            a.walkdata.point3.x = 32000;
            a.walk_script = 0;
        }

        {
            let a = &mut self.actors[n];
            if mode == 1 || mode == -1 {
                a.costume = 0;
                a.room = 0;
                a.pos.x = 0;
                a.pos.y = 0;
                a.facing = 180;
            } else if mode == 2 {
                a.facing = 180;
            }
            a.elevation = 0;
            a.width = 24;
            a.talk_color = 15;
            a.talk_pos_x = 0;
            a.talk_pos_y = -80;
            a.scalex = 0xFF;
            a.scaley = 0xFF;
            a.boxscale = 0xFF;
            a.charset = 0;
            a.sound = [0; 32];
            a.target_facing = a.facing;
            a.last_valid_x = 0;
            a.last_valid_y = 0;

            a.shadow_mode = 0;
            a.layer = 0;
        }

        self.a_stop_actor_moving(n);

        self.a_set_actor_walk_speed(n, 8, 2);

        {
            let a = &mut self.actors[n];
            a.anim_speed = 0;

            a.ignore_boxes = false;
            a.force_clip = 0;
            a.ignore_turns = false;

            a.talk_frequency = 256;
            a.talk_pan = 64;
            a.talk_volume = 127;

            a.init_frame = 1;
            a.walk_frame = 2;
            a.stand_frame = 3;
            a.talk_start_frame = 4;
            a.talk_stop_frame = 5;

            a.walk_script = 0;
            a.talk_script = 0;
        }

        let number = self.actors[n].number as usize;
        self.class_data[number] = 0;

        // Actor_v2::initActor
        let a = &mut self.actors[n];
        a.speedx = 1;
        a.speedy = 1;

        a.init_frame = 2;
        a.walk_frame = 0;
        a.stand_frame = 1;
        a.talk_start_frame = 5;
        a.talk_stop_frame = 4;
    }

    pub fn a_set_box(&mut self, n: usize, box_: i32) {
        self.actors[n].walkbox = box_ as u8;
        self.a_setup_actor_scale(n);
    }

    /// `Actor_v3::setupActorScale`
    pub fn a_setup_actor_scale(&mut self, n: usize) {
        self.actors[n].scalex = 0xFF;
        self.actors[n].scaley = 0xFF;
    }

    pub fn walk_actors(&mut self) {
        for i in 1..self.num_actors as usize {
            if self.a_is_in_current_room(i) {
                self.a_walk_actor(i);
            }
        }
    }

    pub fn a_stop_actor_moving(&mut self, n: usize) {
        if self.actors[n].walk_script != 0 {
            let script = self.actors[n].walk_script as i32;
            self.stop_script(script);
        }

        self.actors[n].moving = 0;
    }

    pub fn a_set_actor_walk_speed(&mut self, n: usize, new_speed_x: u32, new_speed_y: u32) {
        if new_speed_x == self.actors[n].speedx && new_speed_y == self.actors[n].speedy {
            return;
        }

        self.actors[n].speedx = new_speed_x;
        self.actors[n].speedy = new_speed_y;

        if self.actors[n].moving != 0 {
            let next = self.actors[n].walkdata.next;
            self.a_calc_movement_factor(n, next);
        }
    }

    /// `Actor_v3::calcMovementFactor`
    pub fn a_calc_movement_factor(&mut self, n: usize, next: Point) -> i32 {
        if self.actors[n].pos == next {
            self.actors[n].moving |= MF_IN_LEG;
            return 0;
        }

        let diff_x: i32 = next.x as i32 - self.actors[n].pos.x as i32;
        let diff_y: i32 = next.y as i32 - self.actors[n].pos.y as i32;

        {
            let a = &mut self.actors[n];

            // int / uint: both divisions are unsigned.
            a.step_threshold = std::cmp::max((diff_y.abs() as u32) / a.speedy, (diff_x.abs() as u32) / a.step_x);
            let mut delta_x_factor: i32 = a.step_x as i32;
            let mut delta_y_factor: i32 = a.speedy as i32;

            if diff_x < 0 {
                delta_x_factor = delta_x_factor.wrapping_neg();
            }
            if diff_y < 0 {
                delta_y_factor = delta_y_factor.wrapping_neg();
            }

            let x_add: i32 = if delta_x_factor != 0 { diff_x.wrapping_div(delta_x_factor) } else { 0 };
            let y_add: i32 = if delta_y_factor != 0 { diff_y.wrapping_div(delta_y_factor) } else { 0 };
            a.walkdata.x_add = x_add as u16;
            a.walkdata.xfrac = a.walkdata.x_add;
            a.walkdata.y_add = y_add as u16;
            a.walkdata.yfrac = a.walkdata.y_add;
            a.walkdata.cur = a.pos;
            a.walkdata.next = next;
            a.walkdata.delta_x_factor = delta_x_factor;
            a.walkdata.delta_y_factor = delta_y_factor;
            a.walkdata.facing = if diff_x >= 0 {
                if diff_y >= 0 { 1 } else { 0 }
            } else {
                if diff_y >= 0 { 2 } else { 3 }
            };

            // The x/y distance ratio which determines whether to face up/down instead of left/right is different for SCUMM1/2 and SCUMM3.
            a.target_facing = old_dir_to_new_dir(if diff_y.abs().wrapping_mul(a.facing_xy_ratio) > diff_x.abs() {
                3 - (if diff_y >= 0 { 1 } else { 0 })
            } else {
                if diff_x >= 0 { 1 } else { 0 }
            }) as u16;

            a.moving &= !MF_IN_LEG;
            if a.facing != a.target_facing {
                a.moving |= MF_TURN;
            }
        }

        if self.actors[n].walk_frame != self.actors[n].frame || self.actors[n].facing != self.actors[n].target_facing {
            let facing = self.actors[n].facing as i32;
            self.a_start_walk_anim(n, 1, facing);
        }

        if self.actors[n].moving & MF_TURN != 0 {
            0
        } else {
            self.a_actor_walk_step(n)
        }
    }

    /// `Actor_v2::actorWalkStep`
    pub fn a_actor_walk_step(&mut self, n: usize) -> i32 {
        let a = &mut self.actors[n];
        a.need_redraw = true;

        a.walkdata.xfrac = a.walkdata.xfrac.wrapping_add(a.walkdata.x_add);
        if a.walkdata.xfrac as u32 >= a.step_threshold {
            if a.pos.x != a.walkdata.next.x {
                a.pos.x = (a.pos.x as i32).wrapping_add(a.walkdata.delta_x_factor) as i16;
            }
            a.walkdata.xfrac = (a.walkdata.xfrac as u32).wrapping_sub(a.step_threshold) as u16;
        }
        a.walkdata.yfrac = a.walkdata.yfrac.wrapping_add(a.walkdata.y_add);
        if a.walkdata.yfrac as u32 >= a.step_threshold {
            if a.pos.y != a.walkdata.next.y {
                a.pos.y = (a.pos.y as i32).wrapping_add(a.walkdata.delta_y_factor) as i16;
            }
            a.walkdata.yfrac = (a.walkdata.yfrac as u32).wrapping_sub(a.step_threshold) as u16;
        }

        if a.pos == a.walkdata.next {
            a.moving |= MF_IN_LEG;
        }

        0
    }

    pub fn a_start_walk_actor(&mut self, n: usize, dest_x: i32, dest_y: i32, dir: i32) {
        let mut abr = AdjustBoxResult { x: dest_x as i16, y: dest_y as i16, box_: K_INVALID_BOX };

        if !self.a_is_in_current_room(n) {
            self.actors[n].pos.x = abr.x;
            self.actors[n].pos.y = abr.y;
            if !self.actors[n].ignore_turns && dir != -1 {
                self.actors[n].facing = dir as u16;
            }
            self.actors[n].moving = 0;
            let number = self.actors[n].number as i32;
            self.mp_mark_actor_moved(number);
            return;
        }

        abr = self.a_adjust_xy_to_be_in_box(n, abr.x as i32, abr.y as i32);
        if self.actors[n].pos.x == abr.x
            && self.actors[n].pos.y == abr.y
            && (dir == -1 || self.actors[n].facing as i32 == dir)
        {
            return;
        }

        let a = &mut self.actors[n];
        a.walkdata.dest.x = abr.x;
        a.walkdata.dest.y = abr.y;
        a.walkdata.destbox = abr.box_;
        a.walkdata.destdir = dir as i16;
        a.walkdata.point3.x = 32000;
        a.walkdata.curbox = a.walkbox;

        a.moving = (a.moving & !MF_LAST_LEG) | MF_IN_LEG | MF_NEW_LEG;
    }

    pub fn a_start_walk_anim(&mut self, n: usize, cmd: i32, mut angle: i32) {
        if angle == -1 {
            angle = self.actors[n].facing as i32;
        }

        if self.actors[n].walk_script != 0 {
            let mut args = [0i32; NUM_SCRIPT_LOCAL];
            args[0] = self.actors[n].number as i32;
            args[1] = cmd;
            args[2] = angle;
            let script = self.actors[n].walk_script as i32;
            self.run_script(script, true, false, Some(&args[..]), 0);
        } else {
            if cmd == 3 {
                self.a_turn_to_direction(n, angle);
            } else {
                self.a_set_direction(n, angle);
            }

            if cmd == 1 {
                let f = self.actors[n].walk_frame as i32;
                self.a_start_anim_actor(n, f); /* start walk */
            } else if cmd == 3 {
                let f = self.actors[n].stand_frame as i32;
                self.a_start_anim_actor(n, f); /* stop walk */
            }
        }
    }

    /// `Actor_v2::walkActor`
    pub fn a_walk_actor(&mut self, n: usize) {
        if self.actors[n].moving & MF_TURN != 0 {
            let new_dir = self.a_update_actor_direction(n, false);
            if self.actors[n].target_facing as i32 == new_dir {
                self.actors[n].moving &= !MF_TURN;
            }
            self.a_set_direction(n, new_dir);
            return;
        }

        if self.actors[n].moving & MF_NEW_LEG == 0 {
            return;
        }

        if self.actors[n].moving & MF_IN_LEG == 0 {
            self.a_actor_walk_step(n);
        } else {
            if self.actors[n].moving & MF_LAST_LEG != 0 {
                self.actors[n].moving = MF_TURN;
                let f = self.actors[n].stand_frame as i32;
                self.a_start_anim_actor(n, f);
                if self.actors[n].walkdata.destdir != -1 {
                    let d = self.actors[n].walkdata.destdir as i32;
                    self.a_turn_to_direction(n, d);
                }
            } else {
                let mut found_path = Point::default();
                let mut tmp = Point::default();
                let curbox = self.actors[n].walkdata.curbox as i32;
                self.a_set_box(n, curbox);
                if self.actors[n].walkbox == self.actors[n].walkdata.destbox {
                    found_path = self.actors[n].walkdata.dest;
                    self.actors[n].moving |= MF_LAST_LEG;
                } else {
                    let from = self.actors[n].walkbox;
                    let to = self.actors[n].walkdata.destbox;
                    let next_box = self.get_next_box(from, to);
                    if next_box < 0 {
                        self.actors[n].moving |= MF_LAST_LEG;
                        return;
                    }

                    // Can't walk through locked boxes
                    let flags = self.get_box_flags(next_box) as i32;
                    if (flags & K_BOX_LOCKED) != 0 && !((flags & K_BOX_PLAYER_ONLY) != 0 && !self.a_is_player(n)) {
                        self.actors[n].moving |= MF_LAST_LEG;
                        self.actors[n].walkdata.destdir = -1;
                    }

                    self.actors[n].walkdata.curbox = next_box as u8;

                    let px = self.actors[n].pos.x as i32;
                    let py = self.actors[n].pos.y as i32;
                    let curbox = self.actors[n].walkdata.curbox as i32;
                    let walkbox = self.actors[n].walkbox as i32;
                    let coords = self.get_box_coordinates(curbox);
                    get_closest_pt_on_box(&coords, px, py, &mut tmp.x, &mut tmp.y);
                    let coords = self.get_box_coordinates(walkbox);
                    get_closest_pt_on_box(&coords, tmp.x as i32, tmp.y as i32, &mut found_path.x, &mut found_path.y);
                }
                self.a_calc_movement_factor(n, found_path);
            }
        }
    }

    /// `Actor_v2::remapDirection`
    pub fn a_remap_direction(&mut self, n: usize, dir: i32, _is_walking: bool) -> i32 {
        const REMAP_TABLE1: [u8; 32] = [
            0x04, 0x01, 0x02, 0x00, 0x01, 0x02, 0x03, 0x00,
            0x06, 0x01, 0x03, 0x00, 0x01, 0x02, 0x03, 0x00,
            0x07, 0x00, 0x03, 0x00, 0x01, 0x02, 0x03, 0x00,
            0x05, 0x00, 0x02, 0x00, 0x01, 0x02, 0x03, 0x00,
        ];

        const REMAP_TABLE2: [u8; 32] = [
            0x00, 0x01, 0x03, 0x02, 0x03, 0x00, 0x02, 0x00,
            0x00, 0x01, 0x03, 0x02, 0x01, 0x03, 0x01, 0x02,
            0x00, 0x01, 0x03, 0x02, 0x01, 0x00, 0x02, 0x02,
            0x00, 0x01, 0x03, 0x02, 0x03, 0x03, 0x01, 0x01,
        ];

        const REMAP_TABLE3: [u8; 32] = [
            0x00, 0x00, 0x02, 0x00, 0x01, 0x03, 0x02, 0x00,
            0x01, 0x01, 0x02, 0x00, 0x01, 0x03, 0x02, 0x00,
            0x02, 0x01, 0x02, 0x00, 0x01, 0x03, 0x02, 0x00,
            0x03, 0x00, 0x03, 0x00, 0x01, 0x03, 0x02, 0x00,
        ];

        let walkbox = self.actors[n].walkbox as i32;
        let box_flags = (self.get_box_flags(walkbox) & 7) as i32;

        if self.actors[n].moving & !MF_TURN != 0 {
            let idx1 = self.actors[n].walkdata.facing as i32 * 8 + box_flags;
            let idx2 = new_dir_to_old_dir(dir) * 8 + REMAP_TABLE1[idx1 as usize] as i32;
            self.actors[n].target_facing = old_dir_to_new_dir(REMAP_TABLE2[idx2 as usize] as i32) as u16;
        } else {
            let idx = new_dir_to_old_dir(dir) * 8 + box_flags;
            self.actors[n].target_facing = old_dir_to_new_dir(REMAP_TABLE3[idx as usize] as i32) as u16;
        }

        self.actors[n].target_facing as i32 | 0x400
    }

    pub fn a_update_actor_direction(&mut self, n: usize, is_walking: bool) -> i32 {
        const ACTOR_TURN_INTERPOLATE_TABLE: [u8; 16] = [0, 2, 2, 3, 2, 1, 2, 3, 0, 1, 2, 1, 0, 1, 0, 3];

        let target_facing = self.actors[n].target_facing as i32;
        let mut dir = self.a_remap_direction(n, target_facing, is_walking);
        if dir & 0x400 != 0 {
            let idx = new_dir_to_old_dir(dir & 0x3ff) | (new_dir_to_old_dir(self.actors[n].facing as i32) << 2);
            dir = old_dir_to_new_dir(ACTOR_TURN_INTERPOLATE_TABLE[idx as usize] as i32);
        }

        dir
    }

    pub fn a_set_direction(&mut self, n: usize, mut direction: i32) {
        direction = direction.wrapping_add(360) % 360;

        // Do nothing if actor is already facing in the given direction
        if self.actors[n].facing as i32 == direction {
            return;
        }

        self.actors[n].facing = direction as u16;

        // If there is no costume set for this actor, we are finished
        if self.actors[n].costume == 0 {
            return;
        }

        // Update the costume for the new direction (and mark the actor for redraw)
        for i in 0..16 {
            let mut vald: u16 = self.actors[n].cost.frame[i];
            if vald == 0xFFFF {
                continue;
            }
            if (vald & 3) as i32 == new_dir_to_old_dir(self.actors[n].facing as i32) {
                // v1/2 skip the frame only if everything is equal...
                if (vald >> 2) as i32 == self.actors[n].frame as i32 {
                    continue;
                }
            }
            vald >>= 2;
            self.actors[n].frame = vald as u8;
            self.cl_costume_decode_data(n, vald as i32, 0xFFFF);
        }

        self.actors[n].need_redraw = true;
    }

    pub fn a_face_to_object(&mut self, n: usize, obj: i32) {
        let mut x2: i32 = 0;
        let mut y2: i32 = 0;
        let mut dir: i32;
        let mut width: i32 = 0;

        if !self.a_is_in_current_room(n) {
            return;
        }

        if self.get_object_or_actor_xy(obj, &mut x2, &mut y2) == -1 {
            return;
        }

        self.get_object_or_actor_width(obj, &mut width);
        let px = self.actors[n].pos.x as i32;
        let py = self.actors[n].pos.y as i32;
        dir = if px < x2 { 1 } else { 0 };
        if px.wrapping_sub(x2).wrapping_abs() < 2 {
            dir = if py > y2 { 3 } else { 2 };
        }

        dir = old_dir_to_new_dir(dir);

        self.a_turn_to_direction(n, dir);
    }

    pub fn a_turn_to_direction(&mut self, n: usize, newdir: i32) {
        if newdir == -1 || self.actors[n].ignore_turns {
            return;
        }

        self.actors[n].target_facing = newdir as u16;
        self.actors[n].moving |= MF_TURN;
    }

    /// `ScummEngine::putActors` (not used by v2, kept because it is trivial)
    pub fn put_actors(&mut self) {
        for i in 1..self.num_actors as usize {
            if self.a_is_in_current_room(i) {
                self.a_put_actor_cur(i);
            }
        }
    }

    /// `putActor()`
    pub fn a_put_actor_cur(&mut self, n: usize) {
        let (x, y, room) = (self.actors[n].pos.x as i32, self.actors[n].pos.y as i32, self.actors[n].room as i32);
        self.a_put_actor(n, x, y, room);
    }

    /// `putActor(int room)`
    pub fn a_put_actor_room(&mut self, n: usize, room: i32) {
        let (x, y) = (self.actors[n].pos.x as i32, self.actors[n].pos.y as i32);
        self.a_put_actor(n, x, y, room);
    }

    /// `putActor(int x, int y)`
    pub fn a_put_actor_xy(&mut self, n: usize, x: i32, y: i32) {
        let room = self.actors[n].room as i32;
        self.a_put_actor(n, x, y, room);
    }

    /// `putActor(int x, int y, int room)`
    pub fn a_put_actor(&mut self, n: usize, dst_x: i32, dst_y: i32, new_room: i32) {
        if self.actors[n].visible
            && self.current_room as i32 != new_room
            && self.get_talking_actor() == self.actors[n].number as i32
        {
            self.stop_talk();
        }

        let mp_old_room: i32 = self.actors[n].room as i32;

        self.actors[n].pos.x = dst_x as i16;
        self.actors[n].pos.y = dst_y as i16;
        self.actors[n].room = new_room as u8;
        self.actors[n].need_redraw = true;

        if self.scumm_vars[self.var_ego as usize] == self.actors[n].number as i32 {
            self.ego_positioned = true;
        }

        if self.actors[n].visible {
            if self.a_is_in_current_room(n) {
                if self.actors[n].moving != 0 {
                    self.a_stop_actor_moving(n);
                    let f = self.actors[n].stand_frame as i32;
                    self.a_start_anim_actor(n, f);
                }
                self.a_adjust_actor_pos(n);
            } else if mp_old_room == new_room && {
                let room = self.actors[n].room as i32;
                self.mp_is_room_viewed(room)
            } {
                // Moved within a room another player is watching: stay on
                // screen there, and get fitted into its walk boxes later.
                if self.actors[n].moving != 0 {
                    self.a_stop_actor_moving(n);
                    let f = self.actors[n].stand_frame as i32;
                    self.a_start_anim_actor(n, f);
                }
                let number = self.actors[n].number as i32;
                self.mp_mark_actor_moved(number);
            } else {
                self.a_hide_actor(n);
            }
        } else {
            if self.a_is_in_current_room(n) {
                self.a_show_actor(n);
            }
        }
    }

    /// The static `checkXYInBoxBounds(boxnum, x, y, destX, destY)` of actor.cpp:
    /// returns `(dist, destX, destY)`.
    fn check_xy_in_box_bounds_dist(&mut self, boxnum: i32, x: i32, y: i32) -> (i32, i32, i32) {
        let box_ = self.get_box_coordinates(boxnum);
        let mut xmin: i32;
        let mut xmax: i32;
        let dest_x: i32;
        let dest_y: i32;

        let ulx = box_.ul.x as i32;
        let uly = box_.ul.y as i32;
        let urx = box_.ur.x as i32;
        let llx = box_.ll.x as i32;
        let lly = box_.ll.y as i32;
        let lrx = box_.lr.x as i32;

        // First, we determine destY and a range (xmin to xmax) in which destX
        // is contained.
        if y < uly {
            // Point is above the box
            dest_y = uly;
            xmin = ulx;
            xmax = urx;
        } else if y >= lly {
            // Point is below the box
            dest_y = lly;
            xmin = llx;
            xmax = lrx;
        } else if (x >= ulx) && (x >= llx) && (x < urx) && (x < lrx) {
            // Point is strictly inside the box
            dest_y = y;
            xmin = x;
            xmax = x;
        } else {
            // Point is to the left or right of the box,
            // so the y coordinate remains unchanged
            dest_y = y;
            let mut ul = ulx;
            let mut ll = llx;
            let mut ur = urx;
            let mut lr = lrx;
            let mut top = uly;
            let mut bottom = lly;
            let mut cury: i32;

            // Perform a binary search to determine the x coordinate.
            loop {
                xmin = (ul + ll) / 2;
                xmax = (ur + lr) / 2;
                cury = (top + bottom) / 2;

                if cury < y {
                    top = cury;
                    ul = xmin;
                    ur = xmax;
                } else if cury > y {
                    bottom = cury;
                    ll = xmin;
                    lr = xmax;
                }
                if cury == y {
                    break;
                }
            }
        }

        // Now that we have limited the value of destX to a fixed
        // interval, it's a trivial matter to finally determine it.
        if x < xmin {
            dest_x = xmin;
        } else if x > xmax {
            dest_x = xmax;
        } else {
            dest_x = x;
        }

        // Compute the distance of the points. We measure the
        // distance with a granularity of 8x8 blocks only (hence
        // yDist must be divided by 4, as we are using 8x2 pixels
        // blocks for actor coordinates).
        let x_dist = x.wrapping_sub(dest_x).wrapping_abs();
        let y_dist = y.wrapping_sub(dest_y).wrapping_abs() / 4;
        let dist: i32;

        if x_dist < y_dist {
            dist = (x_dist >> 1) + y_dist;
        } else {
            dist = (y_dist >> 1) + x_dist;
        }

        (dist, dest_x, dest_y)
    }

    /// `Actor_v2::adjustXYToBeInBox`
    pub fn a_adjust_xy_to_be_in_box(&mut self, n: usize, dst_x: i32, dst_y: i32) -> AdjustBoxResult {
        let mut abr = AdjustBoxResult { x: dst_x as i16, y: dst_y as i16, box_: K_INVALID_BOX };

        let num_boxes: i32 = self.get_num_boxes() as i32 - 1;
        let mut best_dist: i32 = 0xFF;
        let mut i = 0;
        while i <= num_boxes {
            // MM v0 prioritizes lower boxes, other engines higher boxes
            let box_ = num_boxes - i;
            i += 1;
            let flags = self.get_box_flags(box_) as i32;
            if (flags & K_BOX_INVISIBLE) != 0 && !((flags & K_BOX_PLAYER_ONLY) != 0 && !self.a_is_player(n)) {
                continue;
            }
            let (dist, found_x, found_y) = self.check_xy_in_box_bounds_dist(box_, dst_x, dst_y); // also merged with getClosestPtOnBox
            if dist == 0 {
                abr.x = found_x as i16;
                abr.y = found_y as i16;
                abr.box_ = box_ as u8;

                break;
            }
            if dist < best_dist {
                best_dist = dist;
                abr.x = found_x as i16;
                abr.y = found_y as i16;
                abr.box_ = box_ as u8;
            }
        }

        abr
    }

    pub fn a_adjust_actor_pos(&mut self, n: usize) {
        let (px, py) = (self.actors[n].pos.x as i32, self.actors[n].pos.y as i32);
        let abr = self.a_adjust_xy_to_be_in_box(n, px, py);

        self.actors[n].pos.x = abr.x;
        self.actors[n].pos.y = abr.y;
        self.actors[n].walkdata.destbox = abr.box_;

        self.a_set_box(n, abr.box_ as i32);

        self.actors[n].walkdata.dest.x = -1;

        self.a_stop_actor_moving(n);
        self.actors[n].cost.sound_counter = 0;
        self.actors[n].cost.sound_pos = 0;

        if self.actors[n].walkbox != K_INVALID_BOX {
            let walkbox = self.actors[n].walkbox as i32;
            let flags = self.get_box_flags(walkbox);
            if flags & 7 != 0 {
                let facing = self.actors[n].facing as i32;
                self.a_turn_to_direction(n, facing);
            }
        }
    }

    pub fn get_actor_from_pos(&mut self, x: i32, y: i32) -> i32 {
        if !self.test_gfx_any_usage_bits(x / 8) {
            return 0;
        }

        for i in 1..self.num_actors as usize {
            if i as i32 == self.scumm_vars[self.var_ego as usize] {
                continue;
            }
            let pos_y = self.a_get_pos(i).y as i32;
            let y2: i16 = pos_y as i16;
            let mut y1: i16 = (pos_y - 40 * V12_Y_MULTIPLIER) as i16;

            // Yes, it's really like this in the original code. And it works as intended for
            // e. g. bug #15277 ("MANIAC: Man-Eating Plant should not be selectable as actor")
            if y1 as u16 > 128 {
                y1 = 1;
            }

            if self.test_gfx_usage_bit(x / 8, i as i32)
                && !self.get_class(i as i32, K_OBJECT_CLASS_UNTOUCHABLE)
                && y >= y1 as i32
                && y <= y2 as i32
            {
                return i as i32;
            }
        }

        0
    }

    pub fn a_hide_actor(&mut self, n: usize) {
        if !self.actors[n].visible {
            return;
        }

        if self.actors[n].moving != 0 {
            self.a_stop_actor_moving(n);
            let f = self.actors[n].stand_frame as i32;
            self.a_start_anim_actor(n, f);
        }
        let a = &mut self.actors[n];
        a.visible = false;
        a.cost.sound_counter = 0;
        a.cost.sound_pos = 0;
        a.need_redraw = false;
        a.need_bg_reset = true;
    }

    pub fn a_show_actor(&mut self, n: usize) {
        if self.current_room == 0 || self.actors[n].visible {
            return;
        }

        self.a_adjust_actor_pos(n);

        let costume = self.actors[n].costume as i32;
        self.ensure_resource_loaded(RT_COSTUME, costume);

        self.actors[n].cost.reset();
        let f = self.actors[n].stand_frame as i32;
        self.a_start_anim_actor(n, f);
        let f = self.actors[n].init_frame as i32;
        self.a_start_anim_actor(n, f);
        let f = self.actors[n].talk_stop_frame as i32;
        self.a_start_anim_actor(n, f);

        self.a_stop_actor_moving(n);
        self.actors[n].visible = true;
        self.actors[n].need_redraw = true;
    }

    pub fn show_actors(&mut self) {
        for i in 1..self.num_actors as usize {
            if self.a_is_in_current_room(i) {
                self.a_show_actor(i);
            }
        }
    }

    /// Play sounds associated with actors
    pub fn play_actor_sounds(&mut self) {
        for i in 1..self.num_actors as usize {
            if self.actors[i].cost.sound_counter != 0 && self.a_is_in_current_room(i) {
                self.current_script = 0xFF;
                let sound = self.actors[i].sound[0] as i32;
                // fast mode will flood the queue with walk sounds
                if self.fast_mode == 0 {
                    self.snd_start_sound(sound);
                }
                for j in 1..self.num_actors as usize {
                    self.actors[j].cost.sound_counter = 0;
                }
                return;
            }
        }
    }

    pub fn is_valid_actor(&self, id: i32) -> bool {
        id >= 0 && id < self.num_actors as i32 && self.actors[id as usize].number as i32 == id
    }

    /// `derefActor(id, errmsg)`: the index of the actor in `self.actors`.
    pub fn deref_actor(&self, id: i32) -> usize {
        if !self.is_valid_actor(id) {
            panic!("Invalid actor {}", id);
        }
        id as usize
    }

    pub fn deref_actor_safe(&self, id: i32) -> Option<usize> {
        if !self.is_valid_actor(id) {
            return None;
        }
        Some(id as usize)
    }

    // --- Actor drawing ---

    pub fn process_actors(&mut self) {
        // Make a list of all actors in this room
        let mut sorted_actors: Vec<usize> = Vec::new();
        for i in 1..self.num_actors as usize {
            if self.a_is_in_current_room(i) {
                sorted_actors.push(i);
            }
        }
        self.mp_add_puppets(&mut sorted_actors);
        let numactors = sorted_actors.len();
        if numactors == 0 {
            return;
        }

        // Sort actors by position before drawing them (to ensure that actors
        // in front are drawn after those "behind" them).
        //
        // Note: This algorithm works exactly the way the original engine did.
        // Please resist any urge to 'optimize' this.
        for j in 0..numactors {
            for i in 0..numactors {
                let aj = sorted_actors[j];
                let ai = sorted_actors[i];
                let sc_actor1 = (self.a_get_pos(aj).y as i32).wrapping_sub(self.actors[aj].layer.wrapping_mul(2000));
                let sc_actor2 = (self.a_get_pos(ai).y as i32).wrapping_sub(self.actors[ai].layer.wrapping_mul(2000));
                if sc_actor1 < sc_actor2 {
                    sorted_actors.swap(i, j);
                }
            }
        }

        // Finally draw the now sorted actors
        for k in 0..numactors {
            let a = sorted_actors[k];

            // Draw and animate the actors, except those w/o a costume.
            if self.actors[a].costume != 0 {
                self.a_draw_actor_costume(a);
                // With several players watching one room, animate only once per tick.
                if self.mp_should_animate(a) {
                    self.a_animate_costume(a);
                }
            }
        }
    }

    /// `drawActorCostume(bool hitTestMode = false)`; the hit test mode is v7 only.
    pub fn a_draw_actor_costume(&mut self, n: usize) {
        if self.actors[n].costume == 0 {
            return;
        }

        if !self.actors[n].need_redraw {
            return;
        }

        self.actors[n].need_redraw = false;

        self.a_setup_actor_scale(n);

        self.a_prepare_draw_actor_costume(n);

        // If the actor is partially hidden, redraw it next frame.
        let num_strips = self.gdi.num_strips as i32;
        let draw_to_back_buf = self.actors[n].draw_to_back_buf;
        if self.cr_draw_costume(K_MAIN_VIRT_SCREEN, num_strips, n, draw_to_back_buf) & 1 != 0 {
            self.actors[n].need_redraw = true;
        }

        // Record the vertical extent of the drawn actor
        self.actors[n].top = self.costume_renderer.draw_top;
        self.actors[n].bottom = self.costume_renderer.draw_bottom;
    }

    /// `Actor_v2::prepareDrawActorCostume`; the renderer is always `self.costume_renderer`.
    pub fn a_prepare_draw_actor_costume(&mut self, n: usize) {
        // Actor::prepareDrawActorCostume
        let xstart = self.virtscr[K_MAIN_VIRT_SCREEN].xstart as i32;

        self.costume_renderer.actor_id = self.actors[n].number;
        self.costume_renderer.actor_x = self.actors[n].pos.x as i32 - xstart;
        self.costume_renderer.actor_y = (self.actors[n].pos.y as i32).wrapping_sub(self.actors[n].elevation);

        self.costume_renderer.scale_x = self.actors[n].scalex;
        self.costume_renderer.scale_y = self.actors[n].scaley;

        self.costume_renderer.shadow_mode = self.actors[n].shadow_mode;

        let costume = self.actors[n].costume as i32;
        self.cr_set_costume(costume, 0);
        let palette = self.actors[n].palette;
        self.cr_set_palette(&palette);
        self.cr_set_facing(n);

        if self.actors[n].force_clip != 0 {
            self.costume_renderer.zbuf = self.actors[n].force_clip;
        } else if self.a_is_in_class(n, K_OBJECT_CLASS_NEVER_CLIP) {
            self.costume_renderer.zbuf = 0;
        } else {
            let walkbox = self.actors[n].walkbox as i32;
            self.costume_renderer.zbuf = self.get_mask_from_box(walkbox);
            if self.costume_renderer.zbuf as i32 > self.gdi.num_z_buffer as i32 - 1 {
                self.costume_renderer.zbuf = (self.gdi.num_z_buffer as i32 - 1) as u8;
            }
        }

        self.costume_renderer.draw_top = 0x7fffffff;
        self.costume_renderer.draw_bottom = 0;

        // Actor_v2::prepareDrawActorCostume
        let mut actor_x: i32 = self.actors[n].pos.x as i32;
        let mut actor_y: i32 = (self.actors[n].pos.y as i32).wrapping_sub(self.actors[n].elevation);

        actor_x = actor_x.wrapping_mul(V12_X_MULTIPLIER);
        actor_y = actor_y.wrapping_mul(V12_Y_MULTIPLIER);
        actor_x = actor_x.wrapping_sub(xstart);

        // HACK: We have to adjust the x position by one strip (8 pixels) in
        // V2 games. However, it is not quite clear to me why. And to fully
        // match the original, it seems we have to offset by 2 strips if the
        // actor is facing left (270 degree).
        if self.actors[n].facing == 270 {
            actor_x = actor_x.wrapping_add(16);
        } else {
            actor_x = actor_x.wrapping_add(8);
        }

        self.costume_renderer.actor_x = actor_x;
        self.costume_renderer.actor_y = actor_y;
    }

    pub fn a_start_anim_actor(&mut self, n: usize, mut f: i32) {
        match f {
            CHORE_REDIRECT_INIT => f = self.actors[n].init_frame as i32,
            CHORE_REDIRECT_WALK => f = self.actors[n].walk_frame as i32,
            CHORE_REDIRECT_STAND => f = self.actors[n].stand_frame as i32,
            CHORE_REDIRECT_START_TALK => f = self.actors[n].talk_start_frame as i32,
            CHORE_REDIRECT_STOP_TALK => f = self.actors[n].talk_stop_frame as i32,
            _ => {}
        }

        assert!(f != CHORE_FACE_DIR);

        if self.a_is_in_current_room(n) && self.actors[n].costume != 0 {
            self.actors[n].anim_progress = 0;
            self.actors[n].need_redraw = true;
            self.actors[n].cost.anim_counter = 0;
            // V1 - V2 games don't seem to need a _cost.reset() at this point.
            self.cl_costume_decode_data(n, f, 0xFFFF_FFFF);
            self.actors[n].frame = f as u8;
        }
    }

    pub fn a_animate_actor(&mut self, n: usize, anim: i32) {
        // Format of the input parameter:
        // - The 2 least significant bits are the direction
        // - The rest is the chore command to execute
        let mut chore: i32 = anim >> 2;
        let dir: i32 = old_dir_to_new_dir(anim & 3);

        // Convert into old chore code
        chore = 0x3F - chore + 2;

        match chore {
            2 => {
                // stop walking
                let f = self.actors[n].stand_frame as i32;
                self.a_start_anim_actor(n, f);
                self.a_stop_actor_moving(n);
            }
            3 => {
                // change direction immediately
                self.actors[n].moving &= !MF_TURN;

                self.a_set_direction(n, dir);
            }
            4 => {
                // turn to new direction
                self.a_turn_to_direction(n, dir);
            }
            _ => {
                self.a_start_anim_actor(n, anim >> 2);
            }
        }
    }

    pub fn a_animate_costume(&mut self, n: usize) {
        if self.actors[n].costume == 0 {
            return;
        }

        self.actors[n].anim_progress = self.actors[n].anim_progress.wrapping_add(1);
        if self.actors[n].anim_progress >= self.actors[n].anim_speed {
            self.actors[n].anim_progress = 0;

            let costume = self.actors[n].costume as i32;
            self.cl_load_costume(costume);
            if self.cl_increase_anims(n) {
                self.actors[n].need_redraw = true;
            }
        }
    }

    pub fn redraw_all_actors(&mut self) {
        for i in 1..self.num_actors as usize {
            self.actors[i].need_redraw = true;
            self.actors[i].need_bg_reset = true;
        }
    }

    pub fn set_actor_redraw_flags(&mut self) {
        // Redraw all actors if a full redraw was requested.
        if self.full_redraw
            || (self.var_always_redraw_actors != 0xFF && self.scumm_vars[self.var_always_redraw_actors as usize] != 0)
        {
            for j in 1..self.num_actors as usize {
                self.actors[j].need_redraw = true;
            }
        } else {
            for i in 0..self.gdi.num_strips as i32 {
                let strip = self.screen_start_strip as i32 + i;
                if self.test_gfx_any_usage_bits(strip) {
                    for j in 1..self.num_actors as usize {
                        if self.test_gfx_usage_bit(strip, j as i32) && self.test_gfx_other_usage_bits(strip, j as i32) {
                            self.actors[j].need_redraw = true;
                        }
                    }
                }
            }
        }
    }

    pub fn reset_actor_bgs(&mut self) {
        for i in 0..self.gdi.num_strips as i32 {
            let strip = self.screen_start_strip as i32 + i;
            self.clear_gfx_usage_bit(strip, USAGE_BIT_DIRTY);
            self.clear_gfx_usage_bit(strip, USAGE_BIT_RESTORED);

            for j in 1..self.num_actors as usize {
                if self.test_gfx_usage_bit(strip, j as i32)
                    && ((self.actors[j].top != 0x7fffffff && self.actors[j].need_redraw)
                        || self.actors[j].need_bg_reset)
                {
                    self.clear_gfx_usage_bit(strip, j as i32);
                    let top = self.actors[j].top;
                    let bottom = self.actors[j].bottom;
                    if bottom.wrapping_sub(top) >= 0 {
                        self.gdi_reset_background(top, bottom, i);
                    }
                }
            }
        }

        for i in 1..self.num_actors as usize {
            self.actors[i].need_bg_reset = false;
        }
    }

    pub fn get_talking_actor(&mut self) -> i32 {
        self.scumm_vars[self.var_talk_actor as usize]
    }

    /// The focus rectangle (`_system->setFocusRectangle`) does not exist here.
    pub fn set_talking_actor(&mut self, i: i32) {
        self.scumm_vars[self.var_talk_actor as usize] = i;
    }

    pub fn actor_talk(&mut self, msg: &[u8]) {
        // convertMessageToString(msg, _charsetBuffer, sizeof(_charsetBuffer))
        let mut buf = std::mem::take(&mut self.charset_buffer);
        let size = buf.len() as i32;
        self.convert_message_to_string(msg, &mut buf, size);
        self.charset_buffer = buf;

        if self.actor_to_print_str_for == 0xFF {
            if !self.keep_text {
                self.stop_talk();
            }
            self.set_talking_actor(0xFF);
        } else {
            let oldact: i32;

            let a = self.deref_actor(self.actor_to_print_str_for as i32);

            if !self.a_is_in_current_room(a) {
                oldact = 0xFF;
            } else {
                if !self.keep_text {
                    self.stop_talk();
                }
                let number = self.actors[a].number as i32;
                self.set_talking_actor(number);
                if !self.string[0].no_talk_anim {
                    let f = self.actors[a].talk_start_frame as i32;
                    self.a_run_actor_talk_script(a, f);
                    self.use_talk_anims = true;
                }
                oldact = self.get_talking_actor();
            }
            if oldact >= 0x80 {
                return;
            }
        }

        if self.get_talking_actor() > 0x7F {
            self.charset_color = self.string[0].color as u8;
        } else {
            let act = self.get_talking_actor();
            let a = self.deref_actor(act);
            self.charset_color = self.actors[a].talk_color;
        }
        self.charset_buf_pos = 0;
        self.talk_delay = 0;
        self.have_msg = 0xFF;
        self.scumm_vars[self.var_have_msg as usize] = 0xFF;
        if self.var_charcount != 0xFF {
            self.scumm_vars[self.var_charcount as usize] = 0;
        }
        self.have_actor_speech_msg = true;
        self.mp_on_actor_talk();
        self.display_dialog();
    }

    pub fn a_run_actor_talk_script(&mut self, n: usize, f: i32) {
        if self.get_talking_actor() == 0
            || self.actors[n].room != self.current_room
            || self.actors[n].frame as i32 == f
        {
            return;
        }

        if self.actors[n].talk_script != 0 {
            let script = self.actors[n].talk_script as i32;
            let mut args = [0i32; NUM_SCRIPT_LOCAL];
            args[1] = f;
            args[0] = self.actors[n].number as i32;

            self.run_script(script, true, false, Some(&args[..]), 0);
        } else {
            self.a_start_anim_actor(n, f);
        }
    }

    pub fn stop_talk(&mut self) {
        self.snd_stop_talk_sound();

        self.have_msg = 0;
        self.talk_delay = 0;
        self.sound.digi_snd_mode = DIGI_SND_MODE_EMPTY;

        let act = self.get_talking_actor();
        if act != 0 && act < 0x80 {
            let a = self.deref_actor(act);
            if self.a_is_in_current_room(a) && self.use_talk_anims {
                let f = self.actors[a].talk_stop_frame as i32;
                self.a_run_actor_talk_script(a, f);
                self.use_talk_anims = false;
            }
            self.set_talking_actor(0xFF);
        }

        self.keep_text = false;
        self.restore_charset_bg();
    }

    pub fn a_set_actor_costume(&mut self, n: usize, c: i32) {
        if c == 0 {
            let number = self.actors[n].number as i32;
            self.mp_on_kid_dying(number);
        }

        self.actors[n].costume_needs_init = true;

        if self.actors[n].visible {
            self.a_hide_actor(n);
            self.actors[n].cost.reset();
            self.actors[n].costume = c as u16;
            self.a_show_actor(n);
        } else {
            self.actors[n].costume = c as u16;
            self.actors[n].cost.reset();
        }

        for i in 0..16 {
            self.actors[n].palette[i] = i as u16;
        }
    }

    /// `getActorName`: a pointer to the zero terminated name. The name the
    /// multiplayer host supplies is wrapped in a `Ptr` of its own.
    pub fn a_get_actor_name(&mut self, n: usize) -> Option<Ptr> {
        if let Some(name) = self.mp_name_of(n) {
            return Some(Ptr::new(Rc::new(name), 0));
        }

        let number = self.actors[n].number as i32;
        self.get_resource_address(RT_ACTOR_NAME, number).map(|data| Ptr::new(data, 0))
    }

    pub fn a_get_anim_var(&self, n: usize, var: u8) -> i32 {
        if var > 26 {
            panic!("getAnimVar: {} is out of bounds (0,26)", var);
        }
        self.actors[n].anim_variable[var as usize] as i32
    }

    pub fn a_set_anim_var(&mut self, n: usize, var: u8, value: i32) {
        if var > 26 {
            panic!("setAnimVar: {} is out of bounds (0,26)", var);
        }
        self.actors[n].anim_variable[var as usize] = value as i16;
    }

    pub fn a_class_changed(&mut self, n: usize, cls: i32, value: bool) {
        if cls == K_OBJECT_CLASS_ALWAYS_CLIP {
            self.actors[n].force_clip = value as u8;
        }
        if cls == K_OBJECT_CLASS_IGNORE_BOXES {
            self.actors[n].ignore_boxes = value;
        }
    }

    pub fn a_is_in_class(&mut self, n: usize, cls: i32) -> bool {
        let number = self.actors[n].number as i32;
        self.get_class(number, cls)
    }

    /// `Actor_v2::isPlayer`
    pub fn a_is_player(&mut self, n: usize) -> bool {
        let number = self.actors[n].number as i32;
        self.scumm_vars[42] <= number && number <= self.scumm_vars[43]
    }

    // --- the inline methods of actor.h ---

    pub fn a_is_in_current_room(&self, n: usize) -> bool {
        self.actors[n].room == self.current_room
    }

    pub fn a_get_pos(&self, n: usize) -> Point {
        let mut p = self.actors[n].pos;
        p.x = (p.x as i32).wrapping_mul(V12_X_MULTIPLIER) as i16;
        p.y = (p.y as i32).wrapping_mul(V12_Y_MULTIPLIER) as i16;
        p
    }

    pub fn a_get_real_pos(&self, n: usize) -> Point {
        self.actors[n].pos
    }

    pub fn a_get_room(&self, n: usize) -> i32 {
        self.actors[n].room as i32
    }

    pub fn a_get_facing(&self, n: usize) -> i32 {
        self.actors[n].facing as i32
    }

    pub fn a_set_facing(&mut self, n: usize, new_facing: i32) {
        self.actors[n].facing = new_facing as u16;
    }

    pub fn a_set_anim_speed(&mut self, n: usize, new_anim_speed: u8) {
        self.actors[n].anim_speed = new_anim_speed;
        self.actors[n].anim_progress = 0;
    }

    pub fn a_get_anim_speed(&self, n: usize) -> i32 {
        self.actors[n].anim_speed as i32
    }

    pub fn a_get_anim_progress(&self, n: usize) -> i32 {
        self.actors[n].anim_progress as i32
    }

    pub fn a_get_elevation(&self, n: usize) -> i32 {
        self.actors[n].elevation
    }

    pub fn a_set_elevation(&mut self, n: usize, new_elevation: i32) {
        if self.actors[n].elevation != new_elevation {
            self.actors[n].elevation = new_elevation;
            self.actors[n].need_redraw = true;
        }
    }

    pub fn a_set_palette(&mut self, n: usize, idx: i32, val: i32) {
        self.actors[n].palette[idx as usize] = val as u16;
        self.actors[n].need_redraw = true;
    }

    pub fn a_set_scale(&mut self, n: usize, sx: i32, sy: i32) {
        if sx != -1 {
            self.actors[n].scalex = sx as u8;
        }
        if sy != -1 {
            self.actors[n].scaley = sy as u8;
        }
        self.actors[n].need_redraw = true;
    }
}

// ---------------------------------------------------------------------------
// boxes.cpp
// ---------------------------------------------------------------------------

impl Scumm {
    pub fn get_mask_from_box(&mut self, box_: i32) -> u8 {
        // WORKAROUND for bug #791 and #897. This appears to have been a
        // long standing bug in the original engine?
        if box_ == K_OLD_INVALID_BOX as i32 {
            return 1;
        }

        match self.get_box_base_addr(box_) {
            None => 0,
            Some(ptr) => ptr.at(BOX_V2_MASK),
        }
    }

    pub fn set_box_flags(&mut self, box_: i32, val: i32) {
        /* SCUMM7+ stuff */
        if val & 0xC000 != 0 {
            assert!(box_ >= 0 && box_ < 65);
            self.extra_box_flags[box_ as usize] = val as u16;
        } else {
            let ptr = match self.get_box_base_addr(box_) {
                None => return,
                Some(ptr) => ptr,
            };
            let mut data: Vec<u8> = (*ptr.data).clone();
            data[ptr.off + BOX_V2_FLAGS] = val as u8;
            self.res_set_data(RT_MATRIX, 2, data);
        }
    }

    pub fn get_box_flags(&mut self, box_: i32) -> u8 {
        match self.get_box_base_addr(box_) {
            None => 0,
            Some(ptr) => ptr.at(BOX_V2_FLAGS),
        }
    }

    pub fn set_box_scale(&mut self, box_: i32, _scale: i32) {
        let ptr = self.get_box_base_addr(box_);
        assert!(ptr.is_some());
        panic!("This should not ever be called");
    }

    pub fn get_scale(&mut self, _box: i32, _x: i32, _y: i32) -> i32 {
        255
    }

    pub fn get_box_scale(&mut self, _box: i32) -> i32 {
        255
    }

    pub fn get_num_boxes(&mut self) -> u8 {
        match self.get_resource_address(RT_MATRIX, 2) {
            None => 0,
            Some(ptr) => ptr.first().copied().unwrap_or(0),
        }
    }

    /// `getBoxBaseAddr`: the `Box *` is a `Ptr` to the 8 bytes of a v2 box
    /// (uy, ly, ulx, urx, llx, lrx, mask, flags).
    pub fn get_box_base_addr(&mut self, mut box_: i32) -> Option<Ptr> {
        let ptr = self.get_resource_address(RT_MATRIX, 2);
        let ptr = match ptr {
            Some(ptr) if box_ != K_OLD_INVALID_BOX as i32 => ptr,
            _ => return None,
        };
        let num = ptr.first().copied().unwrap_or(0) as i32;

        // As a workaround, we simply use the last box if the last+1 box is requested.
        // Note that this may cause different behavior than the original game
        // engine exhibited!
        if num == box_ {
            box_ -= 1;
        }

        if box_ < 0 || box_ > num - 1 {
            panic!("box {} is out of bounds (0,{})", box_, num - 1);
        }
        Some(Ptr::new(ptr, box_ as usize * SIZEOF_BOX_V2 + 1))
    }

    pub fn check_xy_in_box_bounds(&mut self, boxnum: i32, x: i32, y: i32) -> bool {
        // Since this method is called by many other methods that take params
        // from e.g. script opcodes, but do not validate the boxnum, we
        // make a check here to filter out invalid boxes.
        if boxnum < 0 || boxnum == K_INVALID_BOX as i32 {
            return false;
        }

        let box_ = self.get_box_coordinates(boxnum);
        let p = Point::new(x as i16, y as i16);

        let (ulx, uly) = (box_.ul.x as i32, box_.ul.y as i32);
        let (urx, ury) = (box_.ur.x as i32, box_.ur.y as i32);
        let (lrx, lry) = (box_.lr.x as i32, box_.lr.y as i32);
        let (llx, lly) = (box_.ll.x as i32, box_.ll.y as i32);

        // Quick check: If the x (resp. y) coordinate of the point is
        // strictly smaller (bigger) than the x (y) coordinates of all
        // corners of the quadrangle, then it certainly is *not* contained
        // inside the quadrangle.
        if x < ulx && x < urx && x < lrx && x < llx {
            return false;
        }

        if x > ulx && x > urx && x > lrx && x > llx {
            return false;
        }

        if y < uly && y < ury && y < lry && y < lly {
            return false;
        }

        if y > uly && y > ury && y > lry && y > lly {
            return false;
        }

        // Finally, fall back to the classic algorithm to compute containment
        // in a convex polygon: For each (oriented) side of the polygon
        // (quadrangle in this case), compute whether p is "left" or "right"
        // from it.
        if !compare_slope(box_.ul, box_.ur, p) {
            return false;
        }

        if !compare_slope(box_.ur, box_.lr, p) {
            return false;
        }

        if !compare_slope(box_.lr, box_.ll, p) {
            return false;
        }

        if !compare_slope(box_.ll, box_.ul, p) {
            return false;
        }

        true
    }

    pub fn get_box_coordinates(&mut self, boxnum: i32) -> BoxCoords {
        let bp = self.get_box_base_addr(boxnum);
        assert!(bp.is_some());
        let bp = bp.unwrap();

        let mut box_ = BoxCoords::default();
        box_.ul.x = bp.at(BOX_V2_ULX) as i16;
        box_.ul.y = bp.at(BOX_V2_UY) as i16;
        box_.ur.x = bp.at(BOX_V2_URX) as i16;
        box_.ur.y = bp.at(BOX_V2_UY) as i16;

        box_.ll.x = bp.at(BOX_V2_LLX) as i16;
        box_.ll.y = bp.at(BOX_V2_LY) as i16;
        box_.lr.x = bp.at(BOX_V2_LRX) as i16;
        box_.lr.y = bp.at(BOX_V2_LY) as i16;
        box_
    }

    pub fn get_box_matrix_base_addr(&mut self) -> Ptr {
        let ptr = self.get_resource_address(RT_MATRIX, 1);
        assert!(ptr.is_some());
        let mut ptr = Ptr::new(ptr.unwrap(), 0);
        if ptr.at(0) == 0xFF {
            ptr = ptr.add(1);
        }
        ptr
    }

    /// Only v0 uses this; kept because it is part of the box matrix reading.
    pub fn get_box_connection_base(&mut self, box_: i32) -> Ptr {
        let mut boxm = self.get_box_matrix_base_addr();

        let mut box_index = 0;

        while box_index != box_ {
            while boxm.at(0) != 0xFF {
                // (the C++ runs off the end of a matrix that is not terminated)
                assert!(boxm.off < boxm.data.len());
                boxm = boxm.add(1);
            }

            boxm = boxm.add(1);
            box_index += 1;
        }

        boxm
    }

    /// Compute if there is a way that connects box 'from' with box 'to'.
    /// Returns the number of a box adjacent to 'from' that is the next on the
    /// way to 'to' (this can be 'to' itself or a third box).
    /// If there is no connection -1 is return.
    pub fn get_next_box(&mut self, from: u8, to: u8) -> i32 {
        let num_of_boxes: i32 = self.get_num_boxes() as i32;

        if from == to {
            return to as i32;
        }

        if to == K_INVALID_BOX {
            return -1;
        }

        if from == K_INVALID_BOX {
            return to as i32;
        }

        assert!((from as i32) < num_of_boxes);
        assert!((to as i32) < num_of_boxes);

        let boxm = self.get_box_matrix_base_addr();

        // The v2 box matrix is a real matrix with numOfBoxes rows and columns.
        // The first numOfBoxes bytes contain indices to the start of the corresponding
        // row (although that seems unnecessary to me - the value is easily computable.
        let boxm = boxm.add(num_of_boxes as usize + boxm.at(from as usize) as usize);
        boxm.at(to as usize) as i8 as i32
    }
}
