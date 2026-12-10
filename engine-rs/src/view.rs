//! What a player's view consists of: the engine state that is saved when
//! their turn ends and put back when the next one starts.

use crate::*;

/// A resource taken out of the resource table.
#[derive(Clone, Default)]
pub struct StolenRes {
    addr: Option<ResData>,
    size: u32,
}

macro_rules! view_fields {
    ($( $name:ident : $ty:ty ),* $(,)?) => {
        /// The plain values, copied out and back.
        #[derive(Clone)]
        pub struct ViewPlain { $( pub $name: $ty ),* }

        impl Scumm {
            fn view_plain_save(&self) -> ViewPlain {
                ViewPlain { $( $name: self.$name.clone() ),* }
            }
            fn view_plain_restore(&mut self, v: ViewPlain) {
                $( self.$name = v.$name; )*
            }
        }
    };
}

view_fields! {
    // Room
    current_room: u8,
    room_resource: i32,
    room_width: i32,
    room_height: i32,
    encd_offs: u32,
    excd_offs: u32,
    im00_offs: u32,
    num_objects_in_room: i32,
    objs: Vec<ObjectData>,
    extra_box_flags: Vec<u16>,
    room_palette: [u8; 256],
    draw_object_que_nr: i32,
    draw_object_que: [u8; 200],
    gfx_usage_bits: Vec<u32>,
    screen_start_strip: i32,
    screen_end_strip: i32,
    camera: CameraData,
    do_effect: bool,
    bg_needs_redraw: bool,
    ego_positioned: bool,
    screen_effect_flag: bool,
    // Scripts
    sentence_num: i32,
    sentence: [SentenceTab; 6],
    // Interface. The verb grid is per player: the keypad and the arcade
    // machine swap it for their own buttons.
    verbs: Vec<VerbSlot>,
    user_put: i8,
    user_state: u16,
    verb_mouse_over: u16,
    mouse_over_box_v2: i8,
    inventory_offset: u16,
    sentence_buf: Vec<u8>,
    // Text
    string: Vec<StringTab>,
    talk_delay: i16,
    have_msg: u8,
    charset_buffer: Vec<u8>,
    charset_buf_pos: i32,
    keep_text: bool,
    msg_count: u8,
    next_left: i32,
    next_top: i32,
    actor_to_print_str_for: u8,
    use_talk_anims: bool,
    have_actor_speech_msg: bool,
    charset_color: u8,
    // Input (engine side)
    mouse: Point,
    virtual_mouse: Point,
    mouse_and_keyboard_stat: u16,
    left_btn_pressed: u8,
    right_btn_pressed: u8,
    key_pressed: KeyState,
}

#[derive(Clone)]
pub struct View {
    pub plain: ViewPlain,

    // Buffers
    matrix: [StolenRes; 3],
    virtscr: Vec<VirtScreen>,
    text_surface: Surface,
    mask_buffer: Vec<u8>,
    room_strips: Option<Box<StripTable>>,
    num_z_buffer: i32,
    img_buf_offs: [i32; 8],

    cut_scene_ptr: [u32; 5],
    cut_scene_script: [u8; 5],
    cut_scene_data: [i16; 5],
    cut_scene_script_index: i16,
    cut_scene_stack_pointer: u8,

    verb_names: Vec<StolenRes>,
    cursor_state: i8,

    cs_str: Rect,
    cs_top: i32,
    cs_left: i32,
    cs_start_left: i32,
    cs_right: i32,
    cs_center: bool,
    cs_has_mask: bool,
    cs_blit_also: bool,
    cs_first_char: bool,
    cs_disable_offs_x: bool,

    // Per-player script variables
    vars: Vec<i32>,
}

// Script variables every player needs a private copy of: the "system"
// variables describing the current view, plus a few game variables the
// sentence script keeps across frames.
const CTX_VARS: [usize; 30] = [
    0, 2, 3, 4, 5, 7, 8, 9, 10, 12, 18, 21, 23, 24, 26, 27, 28, 29, 30, 31, 32, 33, 35, 36, 39, 41, 22, 45, 203, 204,
];

// The accessors the host uses on a saved view.
impl View {
    pub fn user_put(&self) -> i8 {
        self.plain.user_put
    }
}

impl std::ops::Deref for View {
    type Target = ViewPlain;
    fn deref(&self) -> &ViewPlain {
        &self.plain
    }
}

impl std::ops::DerefMut for View {
    fn deref_mut(&mut self) -> &mut ViewPlain {
        &mut self.plain
    }
}

impl Scumm {
    fn view_steal_res(&mut self, type_: i32, idx: usize) -> StolenRes {
        let r = &mut self.res.types[type_ as usize][idx];
        let s = StolenRes { addr: r.address.take(), size: r.size };
        r.size = 0;
        s
    }

    fn view_restore_res(&mut self, type_: i32, idx: usize, src: StolenRes) {
        self.res_nuke_resource(type_, idx as i32);
        let r = &mut self.res.types[type_ as usize][idx];
        r.address = src.addr;
        r.size = src.size;
    }

    /// Take the current view out of the engine.
    pub fn view_save(&mut self) -> Box<View> {
        let plain = self.view_plain_save();
        let matrix = [StolenRes::default(), self.view_steal_res(RT_MATRIX, 1), self.view_steal_res(RT_MATRIX, 2)];
        let mut verb_names = vec![StolenRes::default()];
        for i in 1..self.num_verbs as usize {
            verb_names.push(self.view_steal_res(RT_VERB, i));
        }
        Box::new(View {
            plain,
            matrix,
            virtscr: self.view_take_screens(),
            text_surface: std::mem::replace(&mut self.text_surface, Surface::new()),
            mask_buffer: std::mem::take(&mut self.gdi.mask_buffer),
            room_strips: self.gdi.room_strips.take(),
            num_z_buffer: self.gdi.num_z_buffer,
            img_buf_offs: self.gdi.img_buf_offs,
            cut_scene_ptr: self.vm.cut_scene_ptr,
            cut_scene_script: self.vm.cut_scene_script,
            cut_scene_data: self.vm.cut_scene_data,
            cut_scene_script_index: self.vm.cut_scene_script_index,
            cut_scene_stack_pointer: self.vm.cut_scene_stack_pointer,
            verb_names,
            cursor_state: self.cursor.state,
            cs_str: self.charset.str,
            cs_top: self.charset.top,
            cs_left: self.charset.left,
            cs_start_left: self.charset.start_left,
            cs_right: self.charset.right,
            cs_center: self.charset.center,
            cs_has_mask: self.charset.has_mask,
            cs_blit_also: self.charset.blit_also,
            cs_first_char: self.charset.first_char,
            cs_disable_offs_x: self.charset.disable_offs_x,
            vars: CTX_VARS.iter().map(|&i| self.scumm_vars[i]).collect(),
        })
    }

    /// Make a saved view the engine's current one.
    pub fn view_restore(&mut self, view: Box<View>) {
        let v = *view;
        self.view_plain_restore(v.plain);
        let [_, m1, m2] = v.matrix;
        self.view_restore_res(RT_MATRIX, 1, m1);
        self.view_restore_res(RT_MATRIX, 2, m2);
        self.virtscr = v.virtscr;
        self.text_surface = v.text_surface;
        self.gdi.mask_buffer = v.mask_buffer;
        self.gdi.room_strips = v.room_strips;
        self.gdi.num_z_buffer = v.num_z_buffer;
        self.gdi.img_buf_offs = v.img_buf_offs;
        self.vm.cut_scene_ptr = v.cut_scene_ptr;
        self.vm.cut_scene_script = v.cut_scene_script;
        self.vm.cut_scene_data = v.cut_scene_data;
        self.vm.cut_scene_script_index = v.cut_scene_script_index;
        self.vm.cut_scene_stack_pointer = v.cut_scene_stack_pointer;
        for (i, name) in v.verb_names.into_iter().enumerate() {
            if i >= 1 {
                self.view_restore_res(RT_VERB, i, name);
            }
        }
        self.cursor.state = v.cursor_state;
        self.charset.str = v.cs_str;
        self.charset.top = v.cs_top;
        self.charset.left = v.cs_left;
        self.charset.start_left = v.cs_start_left;
        self.charset.right = v.cs_right;
        self.charset.center = v.cs_center;
        self.charset.has_mask = v.cs_has_mask;
        self.charset.blit_also = v.cs_blit_also;
        self.charset.first_char = v.cs_first_char;
        self.charset.disable_offs_x = v.cs_disable_offs_x;
        for (k, &i) in CTX_VARS.iter().enumerate() {
            self.scumm_vars[i] = v.vars[k];
        }
    }
}

impl Scumm {
    /// A view that gives up its turn keeps its screens' measurements, but
    /// the pixels stay with the engine until another view takes its turn:
    /// whatever draws in between (an actor moved from outside any turn
    /// clears the text line, for one) lands on the screens of the view that
    /// was last looked at, as it does in the C++, where they share memory.
    fn view_take_screens(&mut self) -> Vec<VirtScreen> {
        let mut shells = Vec::with_capacity(self.virtscr.len());
        for vs in self.virtscr.iter_mut() {
            let pixels = std::mem::take(&mut vs.pixels);
            let back_buf = std::mem::take(&mut vs.back_buf);
            shells.push(vs.clone());
            vs.pixels = pixels;
            vs.back_buf = back_buf;
        }
        shells
    }

    /// Hand the pixels the engine still holds to the view they belong to.
    pub fn view_settle_screens(&mut self) {
        let Some(ci) = self.mp.live_screens_of.take() else { return };
        if let Some(v) = self.mp.ctx[ci].view.as_mut() {
            for (i, vs) in self.virtscr.iter_mut().enumerate() {
                if i < v.virtscr.len() {
                    v.virtscr[i].pixels = std::mem::take(&mut vs.pixels);
                    v.virtscr[i].back_buf = std::mem::take(&mut vs.back_buf);
                }
            }
        }
    }

    /// Drop the buffers of a saved view (`MPHost::freeContext`).
    pub fn view_free(&mut self, ci: usize) {
        if self.mp.live_screens_of == Some(ci) {
            self.mp.live_screens_of = None;
            for vs in self.virtscr.iter_mut() {
                vs.pixels = Vec::new();
                vs.back_buf = Vec::new();
            }
        }
        if let Some(v) = self.mp.ctx[ci].view.as_mut() {
            for m in v.matrix.iter_mut() {
                *m = StolenRes::default();
            }
            for n in v.verb_names.iter_mut() {
                *n = StolenRes::default();
            }
            v.text_surface = Surface::new();
            v.room_strips = None;
            v.mask_buffer = Vec::new();
            for vs in v.virtscr.iter_mut() {
                vs.pixels = Vec::new();
                vs.back_buf = Vec::new();
            }
        }
    }

    /// Give the live view screen buffers of its own.
    pub fn view_fresh_screens(&mut self) {
        self.init_screens(self.screen_b as i32, self.screen_h as i32);
        self.text_surface = Surface::new();
        self.text_surface.create(self.screen_width as i16, self.screen_height as i16);
        self.clear_text_surface();
    }

    pub fn view_clear_flashlight(&mut self) {
        self.flashlight.buffer = None;
    }
}
