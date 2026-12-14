//! The script interpreter: `script.cpp`, `script_v2.cpp`, the `o5_*`/`o4_*`/`o3_*`
//! opcodes the v2 table uses, `vars.cpp` (v2) and the reset / main loop pieces
//! of `scumm.cpp`.

use crate::*;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Constants (script.h, scumm.h, object.h, verbs.h, gfx.h, actor.h)
// ---------------------------------------------------------------------------

pub const NUM_SCRIPT_SLOT: usize = 80;
pub const NUM_SCRIPT_LOCAL: usize = 25;
pub const NUM_SENTENCE: usize = 6;

pub const SS_DEAD: u8 = 0;
pub const SS_PAUSED: u8 = 1;
pub const SS_RUNNING: u8 = 2;

pub const K_MAX_CUTSCENE_NUM: usize = 5;
pub const K_MAX_SCRIPT_NESTING: usize = 15;
pub const K_MAX_SCRIPT_NESTING_HE: usize = 40;

pub const K_SCRIPT_NUM_EXCD: i32 = 10001;
pub const K_SCRIPT_NUM_ENCD: i32 = 10002;

const WIO_NOT_FOUND: i32 = -1;
const WIO_INVENTORY: i32 = 0;
const WIO_ROOM: i32 = 1;
const WIO_GLOBAL: i32 = 2;
const WIO_LOCAL: i32 = 3;
const WIO_FLOBJECT: i32 = 4;

/// `OF_OWNER_ROOM` is a member variable in the C++ (0x0F below version 7).
const OF_OWNER_ROOM: i32 = 0x0F;

const PARAM_1: u8 = 0x80;
const PARAM_2: u8 = 0x40;
const PARAM_3: u8 = 0x20;

const SENTENCE_SCRIPT: i32 = 2;

const K_OBJECT_STATE_PICKUPABLE: u8 = 1;
const K_OBJECT_STATE_UNTOUCHABLE: u8 = 2;
const K_OBJECT_STATE_LOCKED: u8 = 4;
const K_OBJECT_STATE_INTRINSIC: u8 = 8;

const USERSTATE_SET_FREEZE: i32 = 0x01;
const USERSTATE_SET_CURSOR: i32 = 0x02;
const USERSTATE_SET_IFACE: i32 = 0x04;
const USERSTATE_FREEZE_ON: i32 = 0x08;
const USERSTATE_CURSOR_ON: i32 = 0x10;
const USERSTATE_IFACE_SENTENCE: i32 = 0x20;
const USERSTATE_IFACE_INVENTORY: i32 = 0x40;
const USERSTATE_IFACE_VERBS: i32 = 0x80;
const USERSTATE_IFACE_ALL: i32 =
    USERSTATE_IFACE_SENTENCE | USERSTATE_IFACE_INVENTORY | USERSTATE_IFACE_VERBS;

const K_VERB_CLICK_AREA: i32 = 1;
const K_INVENTORY_CLICK_AREA: i32 = 3;
const K_TEXT_VERB_TYPE: u8 = 0;

const K_VERB_VIRT_SCREEN: usize = 2;

const V12_X_MULTIPLIER: i32 = 8;
const V12_Y_MULTIPLIER: i32 = 2;
const V12_X_SHIFT: i32 = 3;
const V12_Y_SHIFT: i32 = 1;

const LIGHTMODE_ROOM_LIGHTS_ON: i32 = 1 << 1;
const LIGHTMODE_FLASHLIGHT_ON: i32 = 1 << 2;

/// `MM_SCRIPT(script)`: the script numbers in the comments are those of v0.
const fn mm_script(script: i32) -> i32 {
    script + 5
}

/// `VAR(VAR_FOO)`, usable on both sides of an assignment.
macro_rules! var {
    ($s:expr, $f:ident) => {
        $s.scumm_vars[$s.$f as usize]
    };
}

// ---------------------------------------------------------------------------
// Types (script.h, scumm.h)
// ---------------------------------------------------------------------------

/// `where` and (in other modules' structs) `type` are Rust keywords; the
/// mechanical name is kept as a raw identifier (`where_`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptSlot {
    pub offs: u32,
    pub delay: i32,
    pub number: u16,
    pub delay_frame_count: u16,
    pub freeze_resistant: bool,
    pub recursive: bool,
    pub didexec: bool,
    pub status: u8,
    pub where_: u8,
    pub freeze_count: u8,
    pub cutscene_override: u8,
    pub cycle: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NestedScript {
    pub number: u16,
    pub where_: u8,
    pub slot: u8,
}

/// `VirtualMachineState` (the `vm` member).
#[derive(Clone, Debug)]
pub struct VmState {
    pub cut_scene_ptr: [u32; K_MAX_CUTSCENE_NUM],
    pub cut_scene_script: [u8; K_MAX_CUTSCENE_NUM],
    pub cut_scene_data: [i16; K_MAX_CUTSCENE_NUM],
    pub cut_scene_script_index: i16,
    pub cut_scene_stack_pointer: u8,
    pub slot: [ScriptSlot; NUM_SCRIPT_SLOT],
    pub localvar: [[i32; NUM_SCRIPT_LOCAL + 1]; NUM_SCRIPT_SLOT],
    pub nest: [NestedScript; K_MAX_SCRIPT_NESTING_HE],
    pub num_nested_scripts: u8,
}

impl VmState {
    /// `memset(&vm, 0, sizeof(vm))`
    pub fn new() -> VmState {
        VmState {
            cut_scene_ptr: [0; K_MAX_CUTSCENE_NUM],
            cut_scene_script: [0; K_MAX_CUTSCENE_NUM],
            cut_scene_data: [0; K_MAX_CUTSCENE_NUM],
            cut_scene_script_index: 0,
            cut_scene_stack_pointer: 0,
            slot: [ScriptSlot::default(); NUM_SCRIPT_SLOT],
            localvar: [[0; NUM_SCRIPT_LOCAL + 1]; NUM_SCRIPT_SLOT],
            nest: [NestedScript::default(); K_MAX_SCRIPT_NESTING_HE],
            num_nested_scripts: 0,
        }
    }
}

impl Default for VmState {
    fn default() -> VmState {
        VmState::new()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SentenceTab {
    pub verb: u8,
    pub preposition: u8,
    pub object_a: u16,
    pub object_b: u16,
    pub freeze_count: u8,
}

/// `Rc` identity of two resource addresses (`*_lastCodePtr != _scriptOrgPointer`).
fn same_address(a: &Option<ResData>, b: &Option<ResData>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

impl Scumm {
    // -----------------------------------------------------------------------
    // script.cpp
    // -----------------------------------------------------------------------

    pub fn current_script_slot_is(&self, script: u16) -> bool {
        self.current_script != 0xFF && self.vm.slot[self.current_script as usize].number == script
    }

    /// `ScummEngine::mpIsRoomViewed` (scumm.cpp)
    pub fn mp_is_room_viewed(&mut self, room: i32) -> bool {
        if room == self.current_room as i32 {
            return true;
        }
        self.mp_room_visible_elsewhere(room)
    }

    /// Start executing script 'script' with the given parameters.
    pub fn run_script(
        &mut self,
        script: i32,
        freeze_resistant: bool,
        recursive: bool,
        lvarptr: Option<&[i32]>,
        mut cycle: i32,
    ) {
        if script == 0 {
            return;
        }

        let mp_parent = self.current_script as i32;

        if !recursive {
            self.stop_script(script);
        }

        let script_offs: u32;
        let script_type: u8;

        if script < self.num_global_scripts {
            // Call getResourceAddress to ensure the resource is loaded & its usage count reset
            self.get_resource_address(RT_SCRIPT, script);
            script_offs = self.resource_header_size as u32;
            script_type = WIO_GLOBAL as u8;
        } else {
            script_offs = self.local_script_offsets[(script - self.num_global_scripts) as usize];
            if script_offs == 0 {
                panic!("Local script {} is not in room {}", script, self.room_resource);
            }
            script_type = WIO_LOCAL as u8;
        }

        if cycle == 0 {
            cycle = 1;
        }

        let slot = self.get_script_slot();

        {
            let s = &mut self.vm.slot[slot as usize];
            s.number = script as u16;
            s.offs = script_offs;
            s.status = SS_RUNNING;
            s.where_ = script_type;
            s.freeze_resistant = freeze_resistant;
            s.recursive = recursive;
            s.freeze_count = 0;
            s.delay_frame_count = 0;
            s.cycle = cycle as u8;
        }

        self.mp_on_script_start(slot, script_type, mp_parent);

        self.initialize_locals(slot, lvarptr);

        self.run_script_nested(slot);
    }

    pub fn run_object_script(
        &mut self,
        object: i32,
        entry: i32,
        freeze_resistant: bool,
        recursive: bool,
        vars: Option<&[i32]>,
        mut slot: i32,
        mut cycle: i32,
    ) {
        if object == 0 {
            return;
        }

        if self.mp_intercept_object_script(object, entry) {
            return;
        }

        let where_ = self.where_is_object(object);

        if where_ == WIO_NOT_FOUND {
            return;
        }

        let obcd: u32 = self.get_obcd_offs(object);

        // Find a free object slot, unless one was specified
        if slot == -1 {
            slot = self.get_script_slot();
        }

        let offs = self.get_verb_entrypoint(object, entry);
        if offs == 0 {
            return;
        }

        if cycle == 0 {
            cycle = 1;
        }

        {
            let s = &mut self.vm.slot[slot as usize];
            s.number = object as u16;
            s.offs = obcd.wrapping_add(offs as u32);
            s.status = SS_RUNNING;
            s.where_ = where_ as u8;
            s.freeze_resistant = freeze_resistant;
            s.recursive = recursive;
            s.freeze_count = 0;
            s.delay_frame_count = 0;
            s.cycle = cycle as u8;
        }

        let parent = self.current_script as i32;
        self.mp_on_script_start(slot, where_ as u8, parent);

        self.initialize_locals(slot, vars);

        self.run_script_nested(slot);
    }

    pub fn initialize_locals(&mut self, slot: i32, vars: Option<&[i32]>) {
        match vars {
            None => {
                for i in 0..NUM_SCRIPT_LOCAL {
                    self.vm.localvar[slot as usize][i] = 0;
                }
            }
            Some(vars) => {
                for i in 0..NUM_SCRIPT_LOCAL {
                    self.vm.localvar[slot as usize][i] = vars[i];
                }
            }
        }
    }

    pub fn get_verb_entrypoint(&mut self, obj: i32, entry: i32) -> i32 {
        if self.where_is_object(obj) == WIO_NOT_FOUND {
            return 0;
        }

        let objptr = self.get_obcd_from_object(obj);
        let objptr = objptr.expect("getVerbEntrypoint: objptr");

        let mut verbptr = objptr.add(15);

        loop {
            let b = verbptr.at(0);
            if b == 0 {
                return 0;
            }
            if b as i32 == entry || b == 0xFF {
                break;
            }
            verbptr = verbptr.add(2);
        }

        verbptr.at(1) as i32
    }

    /// Stop script 'script'.
    pub fn stop_script(&mut self, script: i32) {
        if script == 0 {
            return;
        }

        for i in 0..NUM_SCRIPT_SLOT {
            let ss = self.vm.slot[i];
            if script == ss.number as i32
                && ss.status != SS_DEAD
                && (ss.where_ as i32 == WIO_GLOBAL || ss.where_ as i32 == WIO_LOCAL)
            {
                if !self.mp_slot_visible(i as i32, script) {
                    continue;
                }
                let ss = &mut self.vm.slot[i];
                ss.number = 0;
                ss.status = SS_DEAD;
                self.nuke_arrays(i as u8);
                if self.current_script as usize == i {
                    self.current_script = 0xFF;
                }
            }
        }

        for i in 0..self.vm.num_nested_scripts as usize {
            let n = self.vm.nest[i];
            if n.number as i32 == script
                && (n.where_ as i32 == WIO_GLOBAL || n.where_ as i32 == WIO_LOCAL)
            {
                self.nuke_arrays(n.slot);
                let n = &mut self.vm.nest[i];
                n.number = 0;
                n.slot = 0xFF;
                n.where_ = 0xFF;
            }
        }
    }

    /// Stop an object script 'script'.
    pub fn stop_object_script(&mut self, script: i32) {
        if script == 0 {
            return;
        }

        for i in 0..NUM_SCRIPT_SLOT {
            let ss = self.vm.slot[i];
            if script == ss.number as i32
                && ss.status != SS_DEAD
                && (ss.where_ as i32 == WIO_ROOM
                    || ss.where_ as i32 == WIO_INVENTORY
                    || ss.where_ as i32 == WIO_FLOBJECT)
            {
                if !self.mp_slot_is_mine(i as i32) {
                    continue;
                }
                let ss = &mut self.vm.slot[i];
                ss.number = 0;
                ss.status = SS_DEAD;
                self.nuke_arrays(i as u8);
                if self.current_script as usize == i {
                    self.current_script = 0xFF;
                }
            }
        }

        for i in 0..self.vm.num_nested_scripts as usize {
            let n = self.vm.nest[i];
            if n.number as i32 == script
                && (n.where_ as i32 == WIO_ROOM
                    || n.where_ as i32 == WIO_INVENTORY
                    || n.where_ as i32 == WIO_FLOBJECT)
            {
                self.nuke_arrays(n.slot);
                let n = &mut self.vm.nest[i];
                n.number = 0;
                n.slot = 0xFF;
                n.where_ = 0xFF;
            }
        }
    }

    /// Return a free script slot.
    pub fn get_script_slot(&mut self) -> i32 {
        for i in 1..NUM_SCRIPT_SLOT {
            if self.vm.slot[i].status == SS_DEAD {
                return i as i32;
            }
        }
        panic!("Too many scripts running, {} max", NUM_SCRIPT_SLOT);
    }

    /// Run script 'script' nested - eg, within the parent script.
    pub fn run_script_nested(&mut self, script: i32) {
        self.update_script_ptr();

        if self.vm.num_nested_scripts as usize >= K_MAX_SCRIPT_NESTING {
            panic!("Too many nested scripts");
        }

        let nest_idx = self.vm.num_nested_scripts as usize;

        if self.current_script == 0xFF {
            let nest = &mut self.vm.nest[nest_idx];
            nest.number = 0;
            nest.where_ = 0xFF;
        } else {
            // Store information about the currently running script
            let slot = self.vm.slot[self.current_script as usize];
            let nest = &mut self.vm.nest[nest_idx];
            nest.number = slot.number;
            nest.where_ = slot.where_;
            nest.slot = self.current_script;
        }

        self.vm.num_nested_scripts += 1;

        self.current_script = script as u8;
        self.get_script_base_address();
        self.reset_script_pointer();
        self.execute_script();

        if self.vm.num_nested_scripts != 0 {
            self.vm.num_nested_scripts -= 1;
        }

        let nest = self.vm.nest[nest_idx];
        if nest.number != 0 {
            // Try to resume the script which called us, if its status has not changed
            // since it invoked us. In particular, we only resume it if it hasn't been
            // stopped in the meantime, and if it did not already move on.
            let slot = self.vm.slot[nest.slot as usize];
            if slot.number == nest.number
                && slot.where_ == nest.where_
                && slot.status != SS_DEAD
                && slot.freeze_count == 0
            {
                self.current_script = nest.slot;
                self.get_script_base_address();
                self.reset_script_pointer();
                return;
            }
        }
        self.current_script = 0xFF;
    }

    pub fn update_script_ptr(&mut self) {
        if self.current_script == 0xFF {
            return;
        }

        self.vm.slot[self.current_script as usize].offs = self.script_pointer as u32;
    }

    /// Nuke arrays based on script: only HE games have them.
    pub fn nuke_arrays(&mut self, _script_slot: u8) {}

    /// Get the code pointer to a script.
    pub fn get_script_base_address(&mut self) {
        if self.current_script == 0xFF {
            return;
        }

        let ss = self.vm.slot[self.current_script as usize];
        match ss.where_ as i32 {
            WIO_INVENTORY => {
                /* inventory script */
                let mut idx: i32 = 0;
                while idx < self.num_inventory {
                    if self.inventory[idx as usize] == ss.number {
                        break;
                    }
                    idx += 1;
                }
                assert!(idx < self.num_inventory);
                self.script_org_pointer = self.get_resource_address(RT_INVENTORY, idx);
                self.last_code_ptr = Some((RT_INVENTORY, idx));
            }

            WIO_LOCAL | WIO_ROOM => {
                /* room script */
                let room = self.room_resource;
                self.script_org_pointer = self.get_resource_address(RT_ROOM, room);
                assert!(self.room_resource < self.num_rooms);
                self.last_code_ptr = Some((RT_ROOM, room));
            }

            WIO_GLOBAL => {
                /* global script */
                self.script_org_pointer = self.get_resource_address(RT_SCRIPT, ss.number as i32);
                assert!((ss.number as i32) < self.num_scripts);
                self.last_code_ptr = Some((RT_SCRIPT, ss.number as i32));
            }

            WIO_FLOBJECT => {
                /* flobject script */
                let mut idx = self.get_object_index(ss.number as i32);
                assert!(idx != -1);
                idx = self.objs[idx as usize].fl_object_index as i32;
                self.script_org_pointer = self.get_resource_address(RT_FL_OBJECT, idx);
                assert!(idx < self.num_fl_object);
                self.last_code_ptr = Some((RT_FL_OBJECT, idx));
            }

            _ => panic!("Bad type while getting base address"),
        }

        // The following fixes bug #2028. Confirmed against disasm.
        if self.script_org_pointer.is_none() {
            self.vm.slot[self.current_script as usize].status = SS_DEAD;
            self.current_script = 0xFF;
        }
    }

    pub fn reset_script_pointer(&mut self) {
        if self.current_script == 0xFF {
            return;
        }
        self.script_pointer = self.vm.slot[self.current_script as usize].offs as usize;
    }

    /// `*_lastCodePtr`: the address the resource manager currently has for
    /// the resource the running script was fetched from.
    fn script_last_code_address(&self) -> Option<ResData> {
        let (t, i) = self.last_code_ptr?;
        let td = &self.res.types[t as usize];
        if i >= 0 && (i as usize) < td.size() {
            td[i as usize].address.clone()
        } else {
            None
        }
    }

    /// This method checks whether the resource that contains the active script
    /// moved, and if so, updates the script pointer accordingly.
    pub fn refresh_script_pointer(&mut self) {
        if self.last_code_ptr.is_none() {
            return;
        }
        let cur = self.script_last_code_address();
        if !same_address(&cur, &self.script_org_pointer) {
            let oldoffs = self.script_pointer;
            self.get_script_base_address();
            self.script_pointer = oldoffs;
        }
    }

    /// `_scriptPointer[i]`, without advancing.
    fn script_peek(&self, i: usize) -> u8 {
        match &self.script_org_pointer {
            Some(d) => d.get(self.script_pointer.wrapping_add(i)).copied().unwrap_or(0),
            None => 0,
        }
    }

    /// Execute a script - Read opcode, and execute it from the table.
    pub fn execute_script(&mut self) {
        while self.current_script != 0xFF {
            self.opcode = self.fetch_script_byte();
            // V0-V2 games didn't use the didexec flag
            let op = self.opcode;
            self.execute_opcode(op);
        }
    }

    /// `ScummEngine_v2::setupOpcodes` + `executeOpcode`.
    pub fn execute_opcode(&mut self, i: u8) {
        match i {
            0x00 | 0xa0 => self.o5_stop_object_code(),
            0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xa1 | 0xc1 | 0xe1 => self.o2_put_actor(),
            0x02 | 0x82 => self.o5_start_music(),
            0x03 | 0x83 => self.o5_get_actor_room(),
            0x04 | 0x84 => self.o2_is_greater_equal(),
            0x05 | 0x25 | 0x45 | 0x65 | 0x85 | 0xa5 | 0xc5 | 0xe5 => self.o2_draw_object(),
            0x06 | 0x86 => self.o2_get_actor_elevation(),
            0x07 | 0x87 => self.o2_set_state_intrinsic_on(),
            0x08 | 0x88 => self.o5_is_not_equal(),
            0x09 | 0x49 | 0x89 | 0xc9 => self.o5_face_actor(),
            0x0a | 0x8a => self.o2_assign_var_word_indirect(),
            0x0b | 0x4b | 0x8b | 0xcb => self.o2_set_obj_preposition(),
            0x0c | 0x8c => self.o2_resource_routines(),
            0x0d | 0x4d | 0x8d | 0xcd => self.o5_walk_actor_to_actor(),
            0x0e | 0x4e | 0x8e | 0xce => self.o2_put_actor_at_object(),
            0x0f | 0x8f => self.o2_if_state_intrinsic_on(),
            0x10 | 0x90 => self.o5_get_object_owner(),
            0x11 | 0x51 | 0x91 | 0xd1 => self.o5_animate_actor(),
            0x12 | 0x92 => self.o2_pan_camera_to(),
            0x13 | 0x53 | 0x93 | 0xd3 => self.o2_actor_ops(),
            0x14 | 0x94 => self.o5_print(),
            0x15 | 0x55 | 0x95 | 0xd5 => self.o2_actor_from_pos(),
            0x16 | 0x96 => self.o5_get_random_nr(),
            0x17 | 0x97 => self.o2_set_state_touchable(),
            0x18 => self.o5_jump_relative(),
            0x19 | 0x39 | 0x59 | 0x79 | 0x99 | 0xb9 | 0xd9 | 0xf9 => self.o2_do_sentence(),
            0x1a | 0x9a => self.o5_move(),
            0x1b | 0x5b | 0x9b | 0xdb => self.o2_set_bit_var(),
            0x1c | 0x9c => self.o5_start_sound(),
            0x1d | 0x5d | 0x9d | 0xdd => self.o2_if_class_of_is(),
            0x1e | 0x3e | 0x5e | 0x7e | 0x9e | 0xbe | 0xde | 0xfe => self.o2_walk_actor_to(),
            0x1f | 0x9f => self.o2_if_state_touchable(),
            0x20 => self.o5_stop_music(),
            0x22 | 0xa2 => self.o4_save_load_game(),
            0x23 | 0xa3 => self.o2_get_actor_y(),
            0x24 | 0x64 | 0xa4 | 0xe4 => self.o2_load_room_with_ego(),
            0x26 | 0xa6 => self.o5_set_var_range(),
            0x27 | 0xa7 => self.o2_set_state_locked(),
            0x28 => self.o5_equal_zero(),
            0x29 | 0x69 | 0xa9 | 0xe9 => self.o2_set_owner_of(),
            0x2a | 0xaa => self.o2_add_indirect(),
            0x2b => self.o5_delay_variable(),
            0x2c => self.o2_assign_var_byte(),
            0x2d | 0x6d | 0xad | 0xed => self.o2_put_actor_in_room(),
            0x2e => self.o2_delay(),
            0x2f | 0xaf => self.o2_if_state_locked(),
            0x30 | 0xb0 => self.o3_set_box_flags(),
            0x31 | 0xb1 => self.o2_get_bit_var(),
            0x32 | 0xb2 => self.o2_set_camera_at(),
            0x33 | 0x73 | 0xb3 | 0xf3 => self.o2_room_ops(),
            0x34 | 0x74 | 0xb4 | 0xf4 => self.o5_get_dist(),
            0x35 | 0x75 | 0xb5 | 0xf5 => self.o2_find_object(),
            0x36 | 0x76 | 0xb6 | 0xf6 => self.o2_walk_actor_to_object(),
            0x37 | 0xb7 => self.o2_set_state_pickupable(),
            0x38 | 0xb8 => self.o2_is_less_equal(),
            0x3a | 0xba => self.o2_subtract(),
            0x3b | 0xbb => self.o2_wait_for_actor(),
            0x3c | 0xbc => self.o5_stop_sound(),
            0x3d | 0x7d | 0xbd | 0xfd => self.o2_set_actor_elevation(),
            0x3f | 0xbf => self.o2_if_state_pickupable(),
            0x40 => self.o2_cutscene(),
            0x42 | 0xc2 => self.o2_start_script(),
            0x43 | 0xc3 => self.o2_get_actor_x(),
            0x44 | 0xc4 => self.o2_is_less(),
            0x46 => self.o5_increment(),
            0x47 | 0xc7 => self.o2_set_state_intrinsic_off(),
            0x48 | 0xc8 => self.o5_is_equal(),
            0x4a | 0xca => self.o2_chain_script(),
            0x4c => self.o2_wait_for_sentence(),
            0x4f | 0xcf => self.o2_if_state_intrinsic_off(),
            0x50 | 0xd0 => self.o2_pickup_object(),
            0x52 | 0xd2 => self.o5_actor_follow_camera(),
            0x54 | 0xd4 => self.o5_set_object_name(),
            0x56 | 0xd6 => self.o5_get_actor_moving(),
            0x57 | 0xd7 => self.o2_set_state_untouchable(),
            0x58 => self.o2_begin_override(),
            0x5a | 0xda => self.o2_add(),
            0x5c | 0x6b | 0x6e | 0xdc | 0xeb | 0xee => self.o2_dummy(),
            0x5f | 0xdf => self.o2_if_state_untouchable(),
            0x60 | 0xe0 => self.o2_cursor_command(),
            0x62 | 0xe2 => self.o2_stop_script(),
            0x63 | 0xe3 => self.o5_get_actor_facing(),
            0x66 | 0xe6 => self.o5_get_closest_obj_actor(),
            0x67 | 0xe7 => self.o2_set_state_unlocked(),
            0x68 | 0xe8 => self.o5_is_script_running(),
            0x6a | 0xea => self.o2_sub_indirect(),
            0x6c | 0xec => self.o2_get_obj_preposition(),
            0x6f | 0xef => self.o2_if_state_unlocked(),
            0x70 | 0xf0 => self.o2_lights(),
            0x71 | 0xf1 => self.o5_get_actor_costume(),
            0x72 | 0xf2 => self.o5_load_room(),
            0x77 | 0xf7 => self.o2_set_state_unpickupable(),
            0x78 | 0xf8 => self.o2_is_greater(),
            0x7a | 0xfa => self.o2_verb_ops(),
            0x7b | 0xfb => self.o2_get_actor_walk_box(),
            0x7c | 0xfc => self.o5_is_sound_running(),
            0x7f | 0xff => self.o2_if_state_unpickupable(),
            0x80 => self.o5_break_here(),
            0x98 => self.o2_restart(),
            0xa8 => self.o5_not_equal_zero(),
            0xab => self.o2_switch_costume_set(),
            0xac => self.o2_draw_sentence(),
            0xae => self.o2_wait_for_message(),
            0xc0 => self.o2_end_cutscene(),
            0xc6 => self.o5_decrement(),
            0xcc => self.o5_pseudo_room(),
            0xd8 => self.o5_print_ego(),
        }
    }

    pub fn fetch_script_byte(&mut self) -> u8 {
        self.refresh_script_pointer();
        let b = self.script_peek(0);
        self.script_pointer = self.script_pointer.wrapping_add(1);
        b
    }

    pub fn fetch_script_word(&mut self) -> u32 {
        self.refresh_script_pointer();
        let a = self.script_peek(0) as u32 | (self.script_peek(1) as u32) << 8;
        self.script_pointer = self.script_pointer.wrapping_add(2);
        a
    }

    pub fn fetch_script_word_signed(&mut self) -> i32 {
        self.fetch_script_word() as u16 as i16 as i32
    }

    pub fn fetch_script_d_word(&mut self) -> u32 {
        self.refresh_script_pointer();
        let a = self.script_peek(0) as u32
            | (self.script_peek(1) as u32) << 8
            | (self.script_peek(2) as u32) << 16
            | (self.script_peek(3) as u32) << 24;
        self.script_pointer = self.script_pointer.wrapping_add(4);
        a
    }

    pub fn fetch_script_d_word_signed(&mut self) -> i32 {
        self.fetch_script_d_word() as i32
    }

    /// `ScummEngine_v2::readVar`
    pub fn read_var(&mut self, mut var: u32) -> i32 {
        if (14..=16).contains(&var) {
            var = self.scumm_vars[var as usize] as u32;
        }

        assert!(var as i64 <= self.num_variables as i64 - 1, "variable {} (reading)", var);
        self.scumm_vars[var as usize]
    }

    /// `ScummEngine_v2::writeVar`
    pub fn write_var(&mut self, var: u32, mut value: i32) {
        assert!(var as i64 <= self.num_variables as i64 - 1, "variable {} (writing)", var);

        if self.var_cutsceneexit_key != 0xFF && var == self.var_cutsceneexit_key as u32 {
            // Remap the cutscene exit key in earlier games
            if value == 4 || value == 13 || value == 64 {
                value = 27;
            }
        }

        // (The sentence line click workaround is kEnhRestoredContent: off.)

        let value = self.mp_ed_target(var, value);
        self.scumm_vars[var as usize] = value;
    }

    pub fn push(&mut self, a: i32) {
        assert!(self.scumm_stack_pos >= 0 && (self.scumm_stack_pos as usize) < self.vm_stack.len());
        self.vm_stack[self.scumm_stack_pos as usize] = a;
        self.scumm_stack_pos += 1;
    }

    pub fn pop(&mut self) -> i32 {
        assert!(self.scumm_stack_pos >= 1 && (self.scumm_stack_pos as usize) <= self.vm_stack.len());
        self.scumm_stack_pos -= 1;
        self.vm_stack[self.scumm_stack_pos as usize]
    }

    pub fn stop_object_code(&mut self) {
        assert!(self.current_script != 0xFF);
        let cur = self.current_script as usize;
        let ss = self.vm.slot[cur];
        if ss.where_ as i32 == WIO_GLOBAL || ss.where_ as i32 == WIO_LOCAL {
            self.stop_script(ss.number as i32);
        } else {
            let ss = &mut self.vm.slot[cur];
            ss.number = 0;
            ss.status = SS_DEAD;
        }

        let cur = self.current_script;
        self.nuke_arrays(cur);
        self.current_script = 0xFF;
    }

    /// `ScummEngine_v2::runInventoryScript`
    pub fn run_inventory_script(&mut self, _i: i32) {
        self.redraw_v2_inventory();
    }

    /// `ScummEngine_v2::runInventoryScriptEx`
    pub fn run_inventory_script_ex(&mut self, _i: i32) {
        self.redraw_v2_inventory();
        self.draw_sentence();
    }

    pub fn freeze_scripts(&mut self, _flag: i32) {
        for i in 0..NUM_SCRIPT_SLOT {
            if !self.mp_slot_in_freeze_scope(i as i32) {
                continue;
            }
            if self.current_script as usize != i
                && self.vm.slot[i].status != SS_DEAD
                && !self.vm.slot[i].freeze_resistant
            {
                self.vm.slot[i].status |= 0x80;
            }
        }
    }

    pub fn unfreeze_scripts(&mut self) {
        for i in 0..NUM_SCRIPT_SLOT {
            if !self.mp_slot_in_freeze_scope(i as i32) {
                continue;
            }
            self.vm.slot[i].status &= 0x7F;
        }
    }

    pub fn run_all_scripts(&mut self) {
        // With several players the flags are reset once per tick instead.
        if self.mp_is_booting() {
            for i in 0..NUM_SCRIPT_SLOT {
                self.vm.slot[i].didexec = false;
            }
        }

        self.current_script = 0xFF;
        let num_cycles = 1;

        for cycle in 1..=num_cycles {
            for i in 0..NUM_SCRIPT_SLOT {
                if !self.mp_slot_runs_now(i as i32) {
                    continue;
                }
                let s = self.vm.slot[i];
                if s.cycle as i32 == cycle && s.status == SS_RUNNING && !s.didexec {
                    self.current_script = i as u8;
                    self.get_script_base_address();
                    self.reset_script_pointer();
                    self.execute_script();
                }
            }
        }
    }

    pub fn run_exit_script(&mut self) {
        if self.var_exit_script != 0xFF && var!(self, var_exit_script) != 0 {
            let s = var!(self, var_exit_script);
            self.run_script(s, false, false, None, 0);
        }
        if self.excd_offs != 0 {
            let slot = self.get_script_slot();
            self.vm.slot[slot as usize].status = SS_RUNNING;
            self.vm.slot[slot as usize].number = K_SCRIPT_NUM_EXCD as u16;
            self.vm.slot[slot as usize].where_ = WIO_ROOM as u8;
            let parent = self.current_script as i32;
            self.mp_on_script_start(slot, WIO_ROOM as u8, parent);
            let s = &mut self.vm.slot[slot as usize];
            s.offs = self.excd_offs;
            s.freeze_resistant = false;
            s.recursive = false;
            s.freeze_count = 0;
            s.delay_frame_count = 0;
            s.cycle = 1;

            self.initialize_locals(slot, None);
            self.run_script_nested(slot);
        }
        if self.var_exit_script2 != 0xFF && var!(self, var_exit_script2) != 0 {
            let s = var!(self, var_exit_script2);
            self.run_script(s, false, false, None, 0);
        }
    }

    pub fn run_entry_script(&mut self) {
        if self.var_entry_script != 0xFF && var!(self, var_entry_script) != 0 {
            let s = var!(self, var_entry_script);
            self.run_script(s, false, false, None, 0);
        }
        if self.encd_offs != 0 {
            let slot = self.get_script_slot();
            self.vm.slot[slot as usize].status = SS_RUNNING;
            self.vm.slot[slot as usize].number = K_SCRIPT_NUM_ENCD as u16;
            self.vm.slot[slot as usize].where_ = WIO_ROOM as u8;
            let parent = self.current_script as i32;
            self.mp_on_script_start(slot, WIO_ROOM as u8, parent);
            let s = &mut self.vm.slot[slot as usize];
            s.offs = self.encd_offs;
            s.freeze_resistant = false;
            s.recursive = false;
            s.freeze_count = 0;
            s.delay_frame_count = 0;
            s.cycle = 1;
            self.initialize_locals(slot, None);
            self.run_script_nested(slot);
        }
        if self.var_entry_script2 != 0xFF && var!(self, var_entry_script2) != 0 {
            let s = var!(self, var_entry_script2);
            self.run_script(s, false, false, None, 0);
        }
    }

    pub fn kill_scripts_and_resources(&mut self) {
        for i in 0..NUM_SCRIPT_SLOT {
            // Other players' rooms keep running.
            if !self.mp_slot_is_mine(i as i32) {
                continue;
            }
            let w = self.vm.slot[i].where_ as i32;
            if w == WIO_ROOM || w == WIO_FLOBJECT {
                if self.vm.slot[i].cutscene_override != 0 {
                    self.vm.slot[i].cutscene_override = 0;
                }
                self.nuke_arrays(i as u8);
                self.vm.slot[i].status = SS_DEAD;
            } else if w == WIO_LOCAL {
                if self.vm.slot[i].cutscene_override != 0 {
                    self.vm.slot[i].cutscene_override = 0;
                }
                self.nuke_arrays(i as u8);
                self.vm.slot[i].status = SS_DEAD;
            }
        }

        /* Nuke local object names */
        if !self.new_names.is_empty() {
            for i in 0..self.num_new_names {
                let obj = self.new_names[i as usize] as i32;
                if obj != 0 {
                    let owner = self.get_owner(obj);
                    // We can delete custom name resources if either the object is
                    // no longer in use (i.e. not owned by anyone anymore); or if
                    // it is an object which is owned by a room.
                    if owner == 0 || owner == OF_OWNER_ROOM {
                        self.new_names[i as usize] = 0;
                        self.res_nuke_resource(RT_OBJECT_NAME, i);
                    }
                }
            }
        }
    }

    pub fn kill_all_scripts_except_current(&mut self) {
        for i in 0..NUM_SCRIPT_SLOT {
            if i != self.current_script as usize {
                self.vm.slot[i].status = SS_DEAD;
                self.vm.slot[i].cutscene_override = 0;
            }
        }
    }

    pub fn do_sentence(&mut self, verb: i32, object_a: i32, object_b: i32) {
        assert!((self.sentence_num as usize) < NUM_SENTENCE);
        let st = &mut self.sentence[self.sentence_num as usize];
        self.sentence_num += 1;

        st.verb = verb as u8;
        st.object_a = object_a as u16;
        st.object_b = object_b as u16;
        st.preposition = (object_b != 0) as u8;
        st.freeze_count = 0;
    }

    pub fn check_and_run_sentence_script(&mut self) {
        let local_param_list = [0i32; NUM_SCRIPT_LOCAL];

        let sentence_script: i32 = 2;

        if self.is_script_in_use(sentence_script) {
            for i in 0..NUM_SCRIPT_SLOT {
                let ss = self.vm.slot[i];
                if ss.number as i32 == sentence_script
                    && ss.status != SS_DEAD
                    && ss.freeze_count == 0
                    && self.mp_slot_visible(i as i32, sentence_script)
                {
                    return;
                }
            }
        }

        if self.sentence_num == 0 || self.sentence[(self.sentence_num - 1) as usize].freeze_count != 0 {
            return;
        }

        self.sentence_num -= 1;
        let st = self.sentence[self.sentence_num as usize];

        if st.preposition != 0 && st.object_b == st.object_a {
            return;
        }

        var!(self, var_active_verb) = st.verb as i32;
        var!(self, var_active_object1) = st.object_a as i32;
        var!(self, var_active_object2) = st.object_b as i32;
        let allowed = (0 != self.get_verb_entrypoint(st.object_a as i32, st.verb as i32)) as i32;
        var!(self, var_verb_allowed) = allowed;

        self.current_script = 0xFF;
        if sentence_script != 0 {
            self.run_script(sentence_script, false, false, Some(&local_param_list), 0);
        }
    }

    /// `ScummEngine_v2::runInputScript`
    pub fn run_input_script(&mut self, click_area: i32, val: i32, mode: i32) {
        // The kid-switching verb is the "Talk" verb in a shared world.
        if click_area == K_VERB_CLICK_AREA && self.mp_is_talk_verb(val) {
            self.mp_on_talk_verb();
            return;
        }

        let mut args = [0i32; NUM_SCRIPT_LOCAL];
        let verb_script: i32 = 4;

        var!(self, var_click_area) = click_area;
        match click_area {
            K_VERB_CLICK_AREA => {
                // Verb clicked
                var!(self, var_click_verb) = val;
            }
            K_INVENTORY_CLICK_AREA => {
                // Inventory clicked
                var!(self, var_click_object) = val;
            }
            _ => {}
        }

        args[0] = click_area;
        args[1] = val;
        args[2] = mode;

        if verb_script != 0 {
            self.run_script(verb_script, false, false, Some(&args), 0);
        }
    }

    pub fn decrease_script_delay(&mut self, amount: i32) {
        for i in 0..NUM_SCRIPT_SLOT {
            let ss = &mut self.vm.slot[i];
            if ss.status == SS_PAUSED {
                ss.delay = ss.delay.wrapping_sub(amount);
                if ss.delay < 0 {
                    ss.status = SS_RUNNING;
                    ss.delay = 0;
                }
            }
        }
    }

    pub fn is_script_in_use(&self, script: i32) -> bool {
        for i in 0..NUM_SCRIPT_SLOT {
            if self.vm.slot[i].number as i32 == script {
                return true;
            }
        }
        false
    }

    pub fn is_script_running(&mut self, script: i32) -> bool {
        for i in 0..NUM_SCRIPT_SLOT {
            let ss = self.vm.slot[i];
            if ss.number as i32 == script
                && (ss.where_ as i32 == WIO_GLOBAL || ss.where_ as i32 == WIO_LOCAL)
                && ss.status != SS_DEAD
                && self.mp_slot_visible(i as i32, script)
            {
                return true;
            }
        }
        false
    }

    pub fn is_room_script_running(&self, script: i32) -> bool {
        for i in 0..NUM_SCRIPT_SLOT {
            let ss = &self.vm.slot[i];
            if ss.number as i32 == script && ss.where_ as i32 == WIO_ROOM && ss.status != SS_DEAD {
                return true;
            }
        }
        false
    }

    /// `copyScriptString(byte *dst)`: returns what the C++ writes to `dst`
    /// (the string, its terminator, and one more zero).
    pub fn copy_script_string(&mut self) -> Vec<u8> {
        let len = self.res_str_len_script() as usize + 1;
        let mut dst = Vec::with_capacity(len + 1);
        for i in 0..len {
            dst.push(self.script_peek(i));
        }
        self.script_pointer = self.script_pointer.wrapping_add(len);
        dst.push(0);
        dst
    }

    /// Given a pointer to a Scumm string, this function returns the total
    /// byte length of the string data in that resource. To do so it has to
    /// understand certain special characters embedded into the string. The
    /// reason for this function is that sometimes this embedded data
    /// contains zero bytes, thus we can't just use strlen.
    ///
    /// This is `resStrLen(src)` for a non-null `src`; bytes past the end of
    /// the slice read as 0. `resStrLen(nullptr)` is `res_str_len_script`.
    pub fn res_str_len(&mut self, src: &[u8]) -> i32 {
        let mut pos: usize = 0;
        let mut num: i32 = 0;
        loop {
            let mut chr = src.get(pos).copied().unwrap_or(0);
            pos += 1;
            if chr == 0 {
                break;
            }
            num += 1;
            if chr == 0xFF {
                chr = src.get(pos).copied().unwrap_or(0);
                pos += 1;
                num += 1;

                if chr != 1 && chr != 2 && chr != 3 && chr != 8 {
                    pos += 2;
                    num += 2;
                }
            }
        }
        num
    }

    /// `resStrLen(nullptr)`: the length of the string at the script pointer.
    pub fn res_str_len_script(&mut self) -> i32 {
        self.refresh_script_pointer();
        match self.script_org_pointer.clone() {
            Some(d) => {
                let off = self.script_pointer.min(d.len());
                self.res_str_len(&d[off..])
            }
            None => self.res_str_len(&[]),
        }
    }

    pub fn begin_cutscene(&mut self, args: &[i32]) {
        let scr = self.current_script as usize;
        self.vm.slot[scr].cutscene_override = self.vm.slot[scr].cutscene_override.wrapping_add(1);

        self.vm.cut_scene_stack_pointer = self.vm.cut_scene_stack_pointer.wrapping_add(1);
        if self.vm.cut_scene_stack_pointer as usize >= K_MAX_CUTSCENE_NUM {
            panic!("Cutscene stack overflow");
        }

        let sp = self.vm.cut_scene_stack_pointer as usize;
        self.vm.cut_scene_data[sp] = args[0] as i16;
        self.vm.cut_scene_script[sp] = 0;
        self.vm.cut_scene_ptr[sp] = 0;

        self.vm.cut_scene_script_index = scr as i16;
        if var!(self, var_cutscene_start_script) != 0 {
            let s = var!(self, var_cutscene_start_script);
            self.run_script(s, false, false, Some(args), 0);
        }
        self.vm.cut_scene_script_index = 0xFF;
    }

    pub fn end_cutscene(&mut self) {
        let cur = self.current_script as usize;
        let mut args = [0i32; NUM_SCRIPT_LOCAL];

        if self.vm.slot[cur].cutscene_override > 0 {
            // Only terminate if active
            self.vm.slot[cur].cutscene_override -= 1;
        }

        let sp = self.vm.cut_scene_stack_pointer as usize;
        args[0] = self.vm.cut_scene_data[sp] as i32;

        var!(self, var_override) = 0;

        if self.vm.cut_scene_ptr[sp] != 0 && self.vm.slot[cur].cutscene_override > 0 {
            // Only terminate if active
            self.vm.slot[cur].cutscene_override -= 1;
        }

        self.vm.cut_scene_script[sp] = 0;
        self.vm.cut_scene_ptr[sp] = 0;

        if 0 == self.vm.cut_scene_stack_pointer {
            panic!("Cutscene stack underflow");
        }
        self.vm.cut_scene_stack_pointer -= 1;

        if var!(self, var_cutscene_end_script) != 0 {
            let s = var!(self, var_cutscene_end_script);
            self.run_script(s, false, false, Some(&args), 0);
        }
    }

    pub fn abort_cutscene(&mut self) {
        let idx = self.vm.cut_scene_stack_pointer as usize;
        assert!(idx < K_MAX_CUTSCENE_NUM);

        let offs = self.vm.cut_scene_ptr[idx];
        if offs != 0 {
            let ss = &mut self.vm.slot[self.vm.cut_scene_script[idx] as usize];
            ss.offs = offs;
            ss.status = SS_RUNNING;
            ss.freeze_count = 0;

            if ss.cutscene_override > 0 {
                ss.cutscene_override -= 1;
            }

            var!(self, var_override) = 1;
            self.vm.cut_scene_ptr[idx] = 0;
        }
    }

    pub fn begin_override(&mut self) {
        let idx = self.vm.cut_scene_stack_pointer as usize;
        assert!(idx < K_MAX_CUTSCENE_NUM);

        self.vm.cut_scene_ptr[idx] = self.script_pointer as u32;
        self.vm.cut_scene_script[idx] = self.current_script;

        // Skip the jump instruction following the override instruction
        // (the jump is responsible for "skipping" cutscenes, and the reason
        // why we record the current script position in vm.cutScenePtr).
        self.fetch_script_byte();
        self.fetch_script_word();
    }

    pub fn end_override(&mut self) {
        let idx = self.vm.cut_scene_stack_pointer as usize;
        assert!(idx < K_MAX_CUTSCENE_NUM);

        self.vm.cut_scene_ptr[idx] = 0;
        self.vm.cut_scene_script[idx] = 0;
    }

    // -----------------------------------------------------------------------
    // script_v2.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine_v2::getVar`
    pub fn get_var(&mut self) -> i32 {
        let v = self.fetch_script_byte() as u32;
        self.read_var(v)
    }

    /// `ScummEngine_v2::decodeParseString`
    pub fn decode_parse_string(&mut self) {
        let mut buffer: Vec<u8> = Vec::with_capacity(512);

        loop {
            let mut c = self.fetch_script_byte();
            if c == 0 {
                break;
            }

            let insert_space = (c & 0x80) != 0;
            c &= 0x7f;

            if c < 8 {
                // Special codes as seen in displayDialog etc. My guess is that they
                // have a similar function as the corresponding embedded stuff in modern
                // games. Hence for now we convert them to the modern format.
                // This might allow us to reuse the existing code.
                buffer.push(0xFF);
                buffer.push(c);
                if c > 3 {
                    let b = self.fetch_script_byte();
                    buffer.push(b);
                    buffer.push(0);
                }
            } else {
                buffer.push(c);
            }

            if insert_space {
                buffer.push(b' ');
            }
        }
        buffer.push(0);

        let text_slot = 0;
        self.string[text_slot].xpos = 0;
        self.string[text_slot].ypos = 0;
        self.string[text_slot].right = (self.screen_width - 1) as i16;
        self.string[text_slot].center = false;
        self.string[text_slot].overhead = false;

        self.actor_talk(&buffer);
    }

    pub fn get_result_pos_indirect(&mut self) {
        let b = self.fetch_script_byte();
        self.result_var_number = self.scumm_vars[b as usize];
    }

    /// `ScummEngine_v2::getResultPos`
    pub fn get_result_pos(&mut self) {
        self.result_var_number = self.fetch_script_byte() as i32;
    }

    pub fn get_active_object(&mut self) -> i32 {
        self.get_var_or_direct_word(PARAM_1)
    }

    pub fn set_state_common(&mut self, type_: u8) {
        let obj = self.get_active_object();
        let st = self.get_state(obj) | type_ as i32;
        self.put_state(obj, st);
    }

    pub fn clear_state_common(&mut self, type_: u8) {
        let obj = self.get_active_object();
        let st = self.get_state(obj) & !(type_ as i32);
        self.put_state(obj, st);
    }

    pub fn if_state_zero_common(&mut self, type_: u8) {
        let obj = self.get_active_object();

        let cond = (self.get_state(obj) & type_ as i32) != 0;
        self.jump_relative(cond);
    }

    pub fn if_state_not_zero_common(&mut self, type_: u8) {
        let obj = self.get_active_object();

        let cond = (self.get_state(obj) & type_ as i32) == 0;
        self.jump_relative(cond);
    }

    pub fn o2_set_state_intrinsic_on(&mut self) {
        let obj = self.get_active_object();
        let st = self.get_state(obj) | K_OBJECT_STATE_INTRINSIC as i32;
        self.put_state(obj, st);
        self.mark_object_rect_as_dirty(obj);
        self.clear_draw_object_queue();
    }

    pub fn o2_set_state_intrinsic_off(&mut self) {
        let obj = self.get_active_object();
        if self.mp_leaving_live_room() {
            return;
        }
        let st = self.get_state(obj) & !(K_OBJECT_STATE_INTRINSIC as i32);
        self.put_state(obj, st);
        self.mark_object_rect_as_dirty(obj);
        self.clear_draw_object_queue();
    }

    pub fn o2_set_state_locked(&mut self) {
        self.set_state_common(K_OBJECT_STATE_LOCKED);
    }

    pub fn o2_set_state_unlocked(&mut self) {
        self.clear_state_common(K_OBJECT_STATE_LOCKED);
    }

    pub fn o2_set_state_untouchable(&mut self) {
        self.set_state_common(K_OBJECT_STATE_UNTOUCHABLE);
    }

    pub fn o2_set_state_touchable(&mut self) {
        self.clear_state_common(K_OBJECT_STATE_UNTOUCHABLE);
    }

    pub fn o2_set_state_pickupable(&mut self) {
        self.set_state_common(K_OBJECT_STATE_PICKUPABLE);
    }

    pub fn o2_set_state_unpickupable(&mut self) {
        self.clear_state_common(K_OBJECT_STATE_PICKUPABLE);
    }

    pub fn o2_assign_var_word_indirect(&mut self) {
        self.get_result_pos_indirect();
        let v = self.get_var_or_direct_word(PARAM_1);
        self.set_result(v);
    }

    pub fn o2_assign_var_byte(&mut self) {
        self.get_result_pos();
        let v = self.fetch_script_byte() as i32;
        self.set_result(v);
    }

    /// The resource (type, index) `getOBCDFromObject(obj)` points into.
    fn script_obcd_resource(&mut self, obj: i32) -> Option<(i32, i32)> {
        match self.where_is_object(obj) {
            WIO_INVENTORY => {
                for i in 0..self.num_inventory {
                    if self.inventory[i as usize] as i32 == obj {
                        return Some((RT_INVENTORY, i));
                    }
                }
                None
            }
            WIO_ROOM => Some((RT_ROOM, self.room_resource)),
            WIO_FLOBJECT => {
                let mut i = self.num_local_objects - 1;
                while i > 0 {
                    if self.objs[i as usize].obj_nr as i32 == obj {
                        return Some((RT_FL_OBJECT, self.objs[i as usize].fl_object_index as i32));
                    }
                    i -= 1;
                }
                None
            }
            _ => None,
        }
    }

    pub fn o2_set_obj_preposition(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        let unk = self.fetch_script_byte() as i32;

        if self.where_is_object(obj) != WIO_NOT_FOUND {
            // FIXME: this might not work properly the moment we save and restore the game.
            let ptr = self.get_obcd_from_object(obj).expect("o2_setObjPreposition: obcd").add(12);
            if let Some((type_, idx)) = self.script_obcd_resource(obj) {
                let mut data: Vec<u8> = (*ptr.data).clone();
                if ptr.off < data.len() {
                    data[ptr.off] &= 0x1F;
                    data[ptr.off] |= (unk << 5) as u8;
                    self.res_set_data(type_, idx, data);
                }
            }
        }
    }

    pub fn o2_get_obj_preposition(&mut self) {
        self.get_result_pos();
        let obj = self.get_var_or_direct_word(PARAM_1);

        if self.where_is_object(obj) != WIO_NOT_FOUND {
            let ptr = self.get_obcd_from_object(obj).expect("o2_getObjPreposition: obcd").add(12);
            self.set_result((ptr.at(0) >> 5) as i32);
        } else {
            self.set_result(0xFF);
        }
    }

    pub fn o2_set_bit_var(&mut self) {
        let var = self.fetch_script_word() as i32;
        let a = self.get_var_or_direct_byte(PARAM_1) as u8;

        let mut bit_var = var + a as i32;
        let bit_offset = bit_var & 0x0f;
        bit_var >>= 4;

        if self.get_var_or_direct_byte(PARAM_2) != 0 {
            self.scumm_vars[bit_var as usize] |= 1 << bit_offset;
        } else {
            self.scumm_vars[bit_var as usize] &= !(1 << bit_offset);
        }
    }

    pub fn o2_get_bit_var(&mut self) {
        self.get_result_pos();
        let var = self.fetch_script_word() as i32;
        let a = self.get_var_or_direct_byte(PARAM_1) as u8;

        let mut bit_var = var + a as i32;
        let bit_offset = bit_var & 0x0f;
        bit_var >>= 4;

        let r = if (self.scumm_vars[bit_var as usize] & (1 << bit_offset)) != 0 { 1 } else { 0 };
        self.set_result(r);
    }

    pub fn o2_if_state_intrinsic_off(&mut self) {
        self.if_state_zero_common(K_OBJECT_STATE_INTRINSIC);
    }

    pub fn o2_if_state_intrinsic_on(&mut self) {
        self.if_state_not_zero_common(K_OBJECT_STATE_INTRINSIC);
    }

    pub fn o2_if_state_unlocked(&mut self) {
        self.if_state_zero_common(K_OBJECT_STATE_LOCKED);
    }

    pub fn o2_if_state_locked(&mut self) {
        self.if_state_not_zero_common(K_OBJECT_STATE_LOCKED);
    }

    pub fn o2_if_state_touchable(&mut self) {
        self.if_state_zero_common(K_OBJECT_STATE_UNTOUCHABLE);
    }

    pub fn o2_if_state_untouchable(&mut self) {
        self.if_state_not_zero_common(K_OBJECT_STATE_UNTOUCHABLE);
    }

    pub fn o2_if_state_unpickupable(&mut self) {
        self.if_state_zero_common(K_OBJECT_STATE_PICKUPABLE);
    }

    pub fn o2_if_state_pickupable(&mut self) {
        self.if_state_not_zero_common(K_OBJECT_STATE_PICKUPABLE);
    }

    pub fn o2_add_indirect(&mut self) {
        self.get_result_pos_indirect();
        let a = self.get_var_or_direct_word(PARAM_1);
        let r = self.result_var_number as usize;
        self.scumm_vars[r] = self.scumm_vars[r].wrapping_add(a);
    }

    pub fn o2_sub_indirect(&mut self) {
        self.get_result_pos_indirect();
        let a = self.get_var_or_direct_word(PARAM_1);
        let r = self.result_var_number as usize;
        self.scumm_vars[r] = self.scumm_vars[r].wrapping_sub(a);
    }

    pub fn o2_add(&mut self) {
        self.get_result_pos();
        let a = self.get_var_or_direct_word(PARAM_1);
        let r = self.result_var_number as usize;
        self.scumm_vars[r] = self.scumm_vars[r].wrapping_add(a);
    }

    pub fn o2_subtract(&mut self) {
        self.get_result_pos();
        let a = self.get_var_or_direct_word(PARAM_1);
        let r = self.result_var_number as usize;
        self.scumm_vars[r] = self.scumm_vars[r].wrapping_sub(a);
    }

    pub fn o2_wait_for_actor(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        if self.actors[a].moving != 0 {
            self.script_pointer = self.script_pointer.wrapping_sub(2);
            self.o5_break_here();
        }
    }

    pub fn o2_wait_for_message(&mut self) {
        if var!(self, var_have_msg) != 0 {
            self.script_pointer = self.script_pointer.wrapping_sub(1);
            self.o5_break_here();
        }
    }

    pub fn o2_wait_for_sentence(&mut self) {
        if self.sentence_num == 0 && !self.is_script_in_use(SENTENCE_SCRIPT) {
            return;
        }

        self.script_pointer = self.script_pointer.wrapping_sub(1);
        self.o5_break_here();
    }

    pub fn o2_actor_ops(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let arg = self.get_var_or_direct_byte(PARAM_2);

        self.opcode = self.fetch_script_byte();
        if act == 0 && self.opcode == 5 {
            // This case happens in the Zak/MM bootscripts, to set the default talk color (9).
            self.string[0].color = arg as u8;
            return;
        }

        let a = self.deref_actor(act);

        match self.opcode {
            1 => {
                // SO_SOUND
                self.actors[a].sound[0] = arg as u16;
            }
            2 => {
                // SO_PALETTE
                let i = self.fetch_script_byte() as i32;

                self.a_set_palette(a, i, arg);
            }
            3 => {
                // SO_ACTOR_NAME
                let number = self.actors[a].number as i32;
                self.load_ptr_to_resource(RT_ACTOR_NAME, number, None);
            }
            4 => {
                // SO_COSTUME
                self.a_set_actor_costume(a, arg);
            }
            5 => {
                // SO_TALK_COLOR
                self.actors[a].talk_color = arg as u8;
            }
            _ => panic!("o2_actorOps: opcode {} not yet supported", self.opcode),
        }
    }

    pub fn o2_restart(&mut self) {
        // The shared world is restarted by its host process.
        self.mp_request_reset();
        self.stop_object_code();
    }

    pub fn o2_draw_object(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        let xpos = self.get_var_or_direct_byte(PARAM_2);
        let ypos = self.get_var_or_direct_byte(PARAM_3);

        let idx = self.get_object_index(obj);
        if idx == -1 {
            return;
        }

        {
            let od = &mut self.objs[idx as usize];
            if xpos != 0xFF {
                od.walk_x = (od.walk_x as i32 + ((xpos * 8) - od.x_pos as i32)) as i16;
                od.x_pos = (xpos * 8) as i16;
                od.walk_y = (od.walk_y as i32 + ((ypos * 8) - od.y_pos as i32)) as i16;
                od.y_pos = (ypos * 8) as i16;
            }
        }
        self.add_object_to_draw_que(idx);

        let (x, y, w, h, od_obj_nr) = {
            let od = &self.objs[idx as usize];
            (od.x_pos as u16, od.y_pos as u16, od.width, od.height, od.obj_nr)
        };

        let mut i = self.num_local_objects;
        while i > 0 {
            i -= 1;
            let o = &self.objs[i as usize];
            if o.obj_nr != 0
                && o.x_pos as i32 == x as i32
                && o.y_pos as i32 == y as i32
                && o.width == w
                && o.height == h
            {
                let nr = o.obj_nr as i32;
                let st = self.get_state(nr) & !(K_OBJECT_STATE_INTRINSIC as i32);
                self.put_state(nr, st);
            }
        }

        let st = self.get_state(od_obj_nr as i32) | K_OBJECT_STATE_INTRINSIC as i32;
        self.put_state(obj, st);
    }

    pub fn o2_resource_routines(&mut self) {
        // rtInvalid is -1 here
        const RES_TYPES: [i32; 7] = [-1, -1, RT_COSTUME, RT_ROOM, -1, RT_SCRIPT, RT_SOUND];
        let resid = self.get_var_or_direct_byte(PARAM_1);
        let opcode = self.fetch_script_byte() as i32;

        let mut type_ = -1;
        if 0 <= (opcode >> 4) && (opcode >> 4) < RES_TYPES.len() as i32 {
            type_ = RES_TYPES[(opcode >> 4) as usize];
        }

        if (opcode & 0x0f) == 0 || type_ == -1 {
            return;
        }

        // HACK V2 Maniac Mansion tries to load an invalid sound resource in demo script.
        if self.current_script_slot_is(9) && type_ == RT_SOUND && resid == 1 {
            return;
        }

        if (opcode & 0x0f) == 1 {
            self.ensure_resource_loaded(type_, resid);
        } else if (opcode & 1) != 0 {
            self.res_lock(type_, resid);
        } else {
            self.res_unlock(type_, resid);
        }
    }

    pub fn o2_verb_ops(&mut self) {
        let mut verb = self.fetch_script_byte() as i32;
        let slot: i32;

        match verb {
            0 => {
                // SO_DELETE_VERBS
                slot = self.get_var_or_direct_byte(PARAM_1) + 1;
                assert!(0 < slot && slot < self.num_verbs);
                self.kill_verb(slot);
            }

            0xFF => {
                // Verb On/Off
                verb = self.fetch_script_byte() as i32;
                let state = self.fetch_script_byte();
                slot = self.get_verb_slot(verb, 0);
                self.verbs[slot as usize].curmode = state;
            }

            _ => {
                // New Verb
                let x = self.fetch_script_byte() as i32 * 8;
                let y = self.fetch_script_byte() as i32 * 8;
                slot = self.get_var_or_direct_byte(PARAM_1) + 1;
                let prep = self.fetch_script_byte(); // Only used in V1?

                assert!(0 < slot && slot < self.num_verbs);

                let hicolor = self.hi_lite_color_verb_arrow;
                let charset_nr = self.string[0].default.charset;
                let vs = &mut self.verbs[slot as usize];
                vs.verbid = verb as u16;
                vs.color = 2;
                vs.hicolor = hicolor;
                vs.dimcolor = 8;
                vs.r#type = K_TEXT_VERB_TYPE;
                vs.charset_nr = charset_nr;
                vs.curmode = 1;
                vs.saveid = 0;
                vs.key = 0;
                vs.center = false;
                vs.imgindex = 0;
                vs.prep = prep;

                vs.orig_left = x as i16;
                vs.cur_rect.left = vs.orig_left;

                vs.cur_rect.top = y as i16;

                // FIXME: these keyboard map depends on the language of the game.
                // E.g. a german keyboard has 'z' and 'y' swapped, while a french
                // keyboard starts with "azerty", etc.
                const KEYBOARD: [u8; 15] = [
                    b'q', b'w', b'e', b'r', b't', b'a', b's', b'd', b'f', b'g', b'z', b'x', b'c',
                    b'v', b'b',
                ];
                if 1 <= slot && slot <= KEYBOARD.len() as i32 {
                    vs.key = KEYBOARD[(slot - 1) as usize];
                }

                // It follows the verb name
                self.load_ptr_to_resource(RT_VERB, slot, None);

                // In a shared world there are no kids to switch between; the
                // verb's place is taken by one that lets the player speak.
                if self.mp_is_talk_verb(verb) {
                    self.res_create_resource(RT_VERB, slot, b"Talk\0".to_vec());
                }
            }
        }

        // Force redraw of the modified verb slot
        self.draw_verb(slot, 0);
        self.verb_mouse_over(0);
    }

    pub fn o2_do_sentence(&mut self) {
        let a = self.get_var_or_direct_byte(PARAM_1);
        if a == 0xFC {
            self.sentence_num = 0;
            self.stop_script(SENTENCE_SCRIPT);
            return;
        }
        if a == 0xFB {
            self.reset_sentence();
            return;
        }

        assert!((self.sentence_num as usize) < NUM_SENTENCE);
        let sti = self.sentence_num as usize;
        self.sentence_num += 1;

        self.sentence[sti].verb = a as u8;
        self.sentence[sti].object_a = self.get_var_or_direct_word(PARAM_2) as u16;
        self.sentence[sti].object_b = self.get_var_or_direct_word(PARAM_3) as u16;
        self.sentence[sti].preposition = (self.sentence[sti].object_b != 0) as u8;
        self.sentence[sti].freeze_count = 0;

        // Execute or print the sentence
        self.opcode = self.fetch_script_byte();
        match self.opcode {
            0 => {
                // Do nothing (besides setting up the sentence above)
            }
            1 => {
                // Execute the sentence
                self.sentence_num -= 1;

                if self.sentence[sti].verb == 254 {
                    let oa = self.sentence[sti].object_a as i32;
                    self.stop_object_script(oa);
                } else {
                    let is_background_script: bool;
                    let is_special_verb: bool;
                    if self.sentence[sti].verb != 253 && self.sentence[sti].verb != 250 {
                        var!(self, var_active_verb) = self.sentence[sti].verb as i32;
                        var!(self, var_active_object1) = self.sentence[sti].object_a as i32;
                        var!(self, var_active_object2) = self.sentence[sti].object_b as i32;

                        is_background_script = false;
                        is_special_verb = false;
                    } else {
                        is_background_script = self.sentence[sti].verb == 250;
                        is_special_verb = true;
                        self.sentence[sti].verb = 253;
                    }

                    // Check if an object script for this object is already running. If
                    // so, reuse its script slot. Note that we abuse two script flags:
                    // freezeResistant and recursive. We use them to track two
                    // script flags used in V1/V2 games. The main reason we do it this
                    // ugly evil way is to avoid having to introduce yet another save
                    // game revision.
                    let mut slot: i32 = -1;

                    for i in 0..NUM_SCRIPT_SLOT {
                        if !self.mp_slot_is_mine(i as i32) {
                            continue;
                        }
                        let ss = self.vm.slot[i];
                        if self.sentence[sti].object_a == ss.number
                            && ss.freeze_resistant == is_background_script
                            && ss.recursive == is_special_verb
                            && (ss.where_ as i32 == WIO_ROOM
                                || ss.where_ as i32 == WIO_INVENTORY
                                || ss.where_ as i32 == WIO_FLOBJECT)
                        {
                            slot = i as i32;
                            break;
                        }
                    }

                    let oa = self.sentence[sti].object_a as i32;
                    let verb = self.sentence[sti].verb as i32;
                    self.run_object_script(oa, verb, is_background_script, is_special_verb, None, slot, 0);
                }
            }
            2 => {
                // Print the sentence
                self.sentence_num -= 1;

                var!(self, var_sentence_verb) = self.sentence[sti].verb as i32;
                var!(self, var_sentence_object1) = self.sentence[sti].object_a as i32;
                var!(self, var_sentence_object2) = self.sentence[sti].object_b as i32;

                self.o2_draw_sentence();
            }
            _ => panic!("o2_doSentence: unknown subopcode {}", self.opcode),
        }
    }

    pub fn draw_preposition(&mut self, index: i32) {
        // The prepositions, like the fonts, were hard code in the engine. Thus
        // we have to do that, too, and provde localized versions for all the
        // languages MM/Zak are available in.
        const PREPOSITIONS: [&[u8]; 5] = [b" ", b" in", b" with", b" on", b" to"]; // English

        self.sentence_buf.extend_from_slice(PREPOSITIONS[index as usize]);
    }

    pub fn o2_draw_sentence(&mut self) {
        self.draw_sentence();
    }

    pub fn o2_if_class_of_is(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        let clsop = self.get_var_or_direct_byte(PARAM_2);

        let obcd = self.get_obcd_from_object(obj);

        let obcd = match obcd {
            None => {
                self.o5_jump_relative();
                return;
            }
            Some(p) => p,
        };

        let cls = obcd.at(6);
        self.jump_relative((cls as i32 & clsop) == clsop);
    }

    pub fn o2_walk_actor_to(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);

        let a = self.deref_actor(act);

        let x = self.get_var_or_direct_byte(PARAM_2);
        let y = self.get_var_or_direct_byte(PARAM_3);
        if self.mp_edna_held(a) {
            return;
        }

        self.a_start_walk_actor(a, x, y, -1);
    }

    pub fn o2_put_actor(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);

        let a = self.deref_actor(act);
        let x = self.get_var_or_direct_byte(PARAM_2);
        let y = self.get_var_or_direct_byte(PARAM_3);

        if self.mp_leaving_live_room() || self.mp_edna_held(a) {
            return;
        }

        let room = self.actors[a].room as i32;
        self.a_put_actor(a, x, y, room);
    }

    pub fn o2_start_script(&mut self) {
        let script = self.get_var_or_direct_byte(PARAM_1);
        if self.mp_edna_script_blocked(script) {
            return;
        }

        // WORKAROUND bug #2524: In Maniac Mansion, when the door bell
        // rings, then this normally causes Ted Edison to leave his room.
        // This is controlled by script 87. [...] If script 88 or 89 are
        // running (which control the capture resp. imprisonment of the
        // player), then any attempt to start script 87 (which makes Ted go
        // answer the door bell) is simply ignored. This way, the door bell
        // still chimes, but Ted ignores it.
        if script == mm_script(82) {
            if self.is_script_running(mm_script(83)) || self.is_script_running(mm_script(84)) {
                return;
            }
        }

        // WORKAROUND bug #4556: Purple Tentacle can appear in the lab, after being
        // chased out and end up stuck in the room. [...]
        // Our fix is simply to prevent the Cutscene playing, if the lab has already been stormed
        if script == mm_script(150) {
            if self.scumm_vars[120] == 1 {
                return;
            }
        }

        // A room somebody is already in is not started a second time.
        if self.mp_entering_live_room() && self.is_script_running(script) {
            return;
        }

        self.run_script(script, false, false, None, 0);
    }

    pub fn stop_script_common(&mut self, mut script: i32) {
        // WORKAROUND bug #4112: If you enter the lab while Dr. Fred has the power turned off
        // to repair the Zom-B-Matic, the script will be stopped and the power will never turn
        // back on. This fix forces the power on, when the player enters the lab,
        // if the script which turned it off is running
        if self.room_resource == 4 && self.is_script_running(mm_script(138)) {
            if self.current_script_slot_is(163) {
                if script == mm_script(138) {
                    let obj = 157;
                    let st = self.get_state(obj) & !(K_OBJECT_STATE_INTRINSIC as i32);
                    self.put_state(obj, st);
                }
            }
        }

        // FIXME: Nasty hack for bug #1529
        // Don't let the exit script for room 26 stop the script (116), when
        // switching to the dungeon (script 89)
        if self.room_resource == 26 && self.current_script_slot_is(K_SCRIPT_NUM_EXCD as u16) {
            if script == mm_script(111) && self.is_script_running(mm_script(84)) {
                return;
            }
        }

        if self.mp_leaving_live_room() {
            return;
        }

        if script == 0 {
            script = self.vm.slot[self.current_script as usize].number as i32;
        }

        if self.current_script != 0 && self.vm.slot[self.current_script as usize].number as i32 == script {
            self.stop_object_code();
        } else {
            self.stop_script(script);
        }
    }

    pub fn o2_stop_script(&mut self) {
        let s = self.get_var_or_direct_byte(PARAM_1);
        self.stop_script_common(s);
    }

    pub fn o2_pan_camera_to(&mut self) {
        let x = self.get_var_or_direct_byte(PARAM_1) * V12_X_MULTIPLIER;
        self.pan_camera_to(x, 0);
    }

    /// `ScummEngine_v2::walkActorToObject`
    pub fn walk_actor_to_object(&mut self, actor: i32, obj: i32) {
        let (mut x, mut y, mut dir) = (0, 0, 0);
        self.get_object_xy_pos_dir(obj, &mut x, &mut y, &mut dir);

        let a = self.deref_actor(actor);
        let r = self.a_adjust_xy_to_be_in_box(a, x, y);
        x = r.x as i32;
        y = r.y as i32;

        self.a_start_walk_actor(a, x, y, dir);
    }

    pub fn o2_walk_actor_to_object(&mut self) {
        let actor = self.get_var_or_direct_byte(PARAM_1);
        let obj = self.get_var_or_direct_word(PARAM_2);
        if self.mp_edna_held(actor as usize) {
            return;
        }
        if self.where_is_object(obj) != WIO_NOT_FOUND {
            self.walk_actor_to_object(actor, obj);
        }
    }

    pub fn o2_put_actor_at_object(&mut self) {
        let (mut x, mut y) = (0, 0);

        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let obj = self.get_var_or_direct_word(PARAM_2);
        if self.mp_edna_held(a) {
            return;
        }
        if self.where_is_object(obj) != WIO_NOT_FOUND {
            self.get_object_xy_pos_xy(obj, &mut x, &mut y);
            let r = self.a_adjust_xy_to_be_in_box(a, x, y);
            x = r.x as i32;
            y = r.y as i32;
        } else {
            x = 30;
            y = 60;
        }

        let room = self.actors[a].room as i32;
        self.a_put_actor(a, x, y, room);
    }

    pub fn o2_put_actor_in_room(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let room = self.get_var_or_direct_byte(PARAM_2);

        let a = self.deref_actor(act);

        if self.mp_leaving_live_room() || self.mp_edna_held(a) {
            return;
        }

        self.actors[a].room = room as u8;
        if room == 0 {
            self.a_put_actor(a, 0, 0, 0);
        }
    }

    pub fn o2_get_actor_elevation(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let e = self.a_get_elevation(a);
        self.set_result(e);
    }

    pub fn o2_set_actor_elevation(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let elevation = self.get_var_or_direct_byte(PARAM_2) as i8 as i32;

        let a = self.deref_actor(act);
        self.a_set_elevation(a, elevation);
    }

    pub fn o2_actor_from_pos(&mut self) {
        self.get_result_pos();
        let x = self.get_var_or_direct_byte(PARAM_1) * V12_X_MULTIPLIER;
        let y = self.get_var_or_direct_byte(PARAM_2) * V12_Y_MULTIPLIER;
        let r = self.get_actor_from_pos(x, y);
        self.set_result(r);
    }

    pub fn o2_find_object(&mut self) {
        self.get_result_pos();
        let x = self.get_var_or_direct_byte(PARAM_1) * V12_X_MULTIPLIER;
        let y = self.get_var_or_direct_byte(PARAM_2) * V12_Y_MULTIPLIER;
        let obj = self.find_object(x, y);
        self.set_result(obj);
    }

    pub fn o2_get_actor_x(&mut self) {
        self.get_result_pos();

        let a = self.get_var_or_direct_byte(PARAM_1);
        let o = self.actor_to_obj(a);
        let r = self.get_obj_x(o);
        self.set_result(r);
    }

    pub fn o2_get_actor_y(&mut self) {
        self.get_result_pos();

        let a = self.get_var_or_direct_byte(PARAM_1);
        let o = self.actor_to_obj(a);
        let r = self.get_obj_y(o);
        self.set_result(r);
    }

    pub fn o2_is_greater(&mut self) {
        let a = self.get_var() as u16;
        let b = self.get_var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b > a);
    }

    pub fn o2_is_greater_equal(&mut self) {
        let a = self.get_var() as u16;
        let b = self.get_var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b >= a);
    }

    pub fn o2_is_less(&mut self) {
        let a = self.get_var() as u16;
        let b = self.get_var_or_direct_word(PARAM_1) as u16;

        self.jump_relative(b < a);
    }

    pub fn o2_is_less_equal(&mut self) {
        let a = self.get_var() as u16;
        let b = self.get_var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b <= a);
    }

    pub fn o2_lights(&mut self) {
        let a = self.get_var_or_direct_byte(PARAM_1);
        let b = self.fetch_script_byte() as i32;
        let c = self.fetch_script_byte() as i32;

        if c == 0 {
            var!(self, var_current_lights) = a;
        } else if c == 1 {
            self.flashlight.x_strips = a as u16;
            self.flashlight.y_strips = b as u16;
        }
        self.full_redraw = true;
    }

    pub fn o2_load_room_with_ego(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        let room = self.get_var_or_direct_byte(PARAM_2);

        let ego = var!(self, var_ego);
        let a = self.deref_actor(ego);

        // The original interpreter sets the actors new room X/Y to the last rooms X/Y
        // This fixes a problem with MM: script 161 in room 12, the 'Oomph!' script
        // This scripts runs before the actor position is set to the correct room entry location
        let px = self.a_get_pos(a).x as i32;
        let py = self.a_get_pos(a).y as i32;
        self.a_put_actor(a, px, py, room);
        self.ego_positioned = false;

        let x = self.fetch_script_byte() as i8 as i32;
        let y = self.fetch_script_byte() as i8 as i32;

        let aroom = self.actors[a].room as i32;
        self.start_scene(aroom, Some(a), obj);

        let (mut x2, mut y2, mut dir) = (0, 0, 0);
        self.get_object_xy_pos_dir(obj, &mut x2, &mut y2, &mut dir);
        let r = self.a_adjust_xy_to_be_in_box(a, x2, y2);
        x2 = r.x as i32;
        y2 = r.y as i32;
        let cur_room = self.current_room as i32;
        self.a_put_actor(a, x2, y2, cur_room);
        self.a_set_direction(a, dir + 180);

        let px = self.a_get_pos(a).x;
        self.camera.cur.x = px;
        self.camera.dest.x = px;
        let px = self.a_get_pos(a).x as i32;
        let py = self.a_get_pos(a).y as i32;
        self.set_camera_at(px, py);
        self.set_camera_follows(a, false);

        self.full_redraw = true;

        self.reset_sentence();

        if x >= 0 && y >= 0 {
            self.a_start_walk_actor(a, x, y, -1);
        }
        self.run_script(5, false, false, None, 0);
    }

    pub fn o2_set_owner_of(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        let owner = self.get_var_or_direct_byte(PARAM_2);

        self.set_owner_of(obj, owner);
    }

    pub fn o2_delay(&mut self) {
        let mut delay = self.fetch_script_byte() as i32;
        delay |= (self.fetch_script_byte() as i32) << 8;
        delay |= (self.fetch_script_byte() as i32) << 16;
        delay = 0xFFFFFF - delay;

        assert!(self.current_script != 0xFF);
        self.vm.slot[self.current_script as usize].delay = delay;
        self.vm.slot[self.current_script as usize].status = SS_PAUSED;
        self.o5_break_here();
    }

    pub fn o2_set_camera_at(&mut self) {
        let at = self.get_var_or_direct_byte(PARAM_1) * V12_X_MULTIPLIER;
        self.set_camera_at_ex(at);
    }

    pub fn o2_room_ops(&mut self) {
        let mut a = self.get_var_or_direct_byte(PARAM_1);
        let mut b = self.get_var_or_direct_byte(PARAM_2);

        self.opcode = self.fetch_script_byte();
        match self.opcode & 0x1F {
            1 => {
                // SO_ROOM_SCROLL
                a *= 8;
                b *= 8;
                if a < (self.screen_width / 2) {
                    a = self.screen_width / 2;
                }
                if b < (self.screen_width / 2) {
                    b = self.screen_width / 2;
                }
                if a > self.room_width - (self.screen_width / 2) {
                    a = self.room_width - (self.screen_width / 2);
                }
                if b > self.room_width - (self.screen_width / 2) {
                    b = self.room_width - (self.screen_width / 2);
                }
                var!(self, var_camera_min_x) = a;
                var!(self, var_camera_max_x) = b;
            }
            2 => {
                // SO_ROOM_COLOR
                self.room_palette[b as usize] = a as u8;
                self.full_redraw = true;
            }
            _ => {}
        }
    }

    pub fn o2_cutscene(&mut self) {
        let cur = self.current_script as i32;
        self.mp_on_cutscene(cur);

        self.vm.cut_scene_data[0] =
            (self.user_state as i32 | (if self.user_put != 0 { 16 } else { 0 })) as i16;
        self.vm.cut_scene_data[1] = var!(self, var_cursorstate) as i16;
        self.vm.cut_scene_data[2] = self.current_room as i16;
        self.vm.cut_scene_data[3] = self.camera.mode as i16;

        var!(self, var_cursorstate) = 200;

        // Hide inventory, freeze scripts, hide cursor
        self.set_user_state(
            (USERSTATE_SET_IFACE | USERSTATE_SET_CURSOR | USERSTATE_SET_FREEZE | USERSTATE_FREEZE_ON) as u8,
        );

        self.sentence_num = 0;
        self.stop_script(SENTENCE_SCRIPT);
        self.reset_sentence();

        self.vm.cut_scene_ptr[0] = 0;
    }

    pub fn o2_end_cutscene(&mut self) {
        self.mp_on_end_cutscene();

        self.vm.cut_scene_stack_pointer = 0;

        var!(self, var_override) = 0;
        self.vm.cut_scene_script[0] = 0;
        self.vm.cut_scene_ptr[0] = 0;

        var!(self, var_cursorstate) = self.vm.cut_scene_data[1] as i32;

        // Reset user state to values before cutscene
        let st = self.vm.cut_scene_data[0] as i32
            | USERSTATE_SET_IFACE
            | USERSTATE_SET_CURSOR
            | USERSTATE_SET_FREEZE;
        self.set_user_state(st as u8);

        let ego = var!(self, var_ego);
        self.actor_follow_camera(ego);
    }

    pub fn o2_begin_override(&mut self) {
        self.vm.cut_scene_ptr[0] = self.script_pointer as u32;
        self.vm.cut_scene_script[0] = self.current_script;

        // Skip the jump instruction following the override instruction
        self.fetch_script_byte();
        self.fetch_script_word();
    }

    pub fn o2_chain_script(&mut self) {
        let script = self.get_var_or_direct_byte(PARAM_1);
        if self.mp_edna_script_blocked(script) {
            return;
        }
        let cur = self.current_script as i32;
        self.mp_set_chain_parent(cur);
        let number = self.vm.slot[self.current_script as usize].number as i32;
        self.stop_script(number);
        self.current_script = 0xFF;
        self.run_script(script, false, false, None, 0);
    }

    pub fn o2_pickup_object(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);

        if obj < 1 {
            panic!(
                "pickupObject received invalid index {} (script {})",
                obj, self.vm.slot[self.current_script as usize].number
            );
        }

        if self.get_object_index(obj) == -1 {
            return;
        }

        // Don't take an object twice
        if self.where_is_object(obj) == WIO_INVENTORY {
            return;
        }

        let room = self.room_resource as u32;
        self.add_object_to_inventory(obj as u32, room);
        self.mark_object_rect_as_dirty(obj);
        let ego = var!(self, var_ego);
        self.put_owner(obj, ego);
        let st = self.get_state(obj)
            | K_OBJECT_STATE_INTRINSIC as i32
            | K_OBJECT_STATE_UNTOUCHABLE as i32;
        self.put_state(obj, st);
        self.clear_draw_object_queue();

        self.run_inventory_script(1);
    }

    pub fn o2_cursor_command(&mut self) {
        // TODO: Define the magic numbers
        let cmd = self.get_var_or_direct_word(PARAM_1) as u16;
        let state = (cmd >> 8) as u8;

        if (cmd & 0xFF) != 0 {
            var!(self, var_cursorstate) = (cmd & 0xFF) as i32;
        }

        self.set_user_state(state);
    }

    pub fn set_user_state(&mut self, state: u8) {
        let state = state as i32;
        if (state & USERSTATE_SET_IFACE) != 0 {
            // Userface
            self.user_state = (state & USERSTATE_IFACE_ALL) as u16;
        }

        if (state & USERSTATE_SET_FREEZE) != 0 {
            // Freeze
            if (state & USERSTATE_FREEZE_ON) != 0 {
                self.freeze_scripts(0);
            } else {
                self.unfreeze_scripts();
            }
        }

        if (state & USERSTATE_SET_CURSOR) != 0 {
            // Cursor Show/Hide
            if (state & USERSTATE_CURSOR_ON) != 0 {
                self.user_put = 1;
                self.cursor.state = 1;
            } else {
                self.user_put = 0;
                self.cursor.state = 0;
            }
        }

        // Hide all verbs and inventory
        let mut rect = Rect::default();
        rect.top = self.virtscr[K_VERB_VIRT_SCREEN].topline as i16;
        rect.bottom = (self.virtscr[K_VERB_VIRT_SCREEN].topline as i32 + 8 * 88) as i16;
        rect.right = (self.virtscr[K_VERB_VIRT_SCREEN].w as i32 - 1) as i16;
        rect.left = 0;
        self.restore_background(rect, 0);

        // Draw all verbs and inventory
        self.redraw_verbs();
        self.run_inventory_script_ex(1);
    }

    pub fn o2_get_actor_walk_box(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let r = if self.a_is_in_current_room(a) { self.actors[a].walkbox as i32 } else { 0xFF };
        self.set_result(r);
    }

    pub fn o2_dummy(&mut self) {
        // Opcode 0xEE is used in maniac and zak but has no purpose
    }

    pub fn o2_switch_costume_set(&mut self) {
        // NES version of maniac uses this to switch between the two
        // groups of costumes it has
        self.o2_dummy();
    }

    pub fn reset_sentence(&mut self) {
        var!(self, var_sentence_verb) = var!(self, var_backup_verb);
        var!(self, var_sentence_object1) = 0;
        var!(self, var_sentence_object2) = 0;
        var!(self, var_sentence_preposition) = 0;
    }

    // -----------------------------------------------------------------------
    // script_v5.cpp / script_v4.cpp / script_v3.cpp, as the v2 table uses them
    // -----------------------------------------------------------------------

    pub fn get_var_or_direct_byte(&mut self, mask: u8) -> i32 {
        if (self.opcode & mask) != 0 {
            return self.get_var();
        }
        self.fetch_script_byte() as i32
    }

    pub fn get_var_or_direct_word(&mut self, mask: u8) -> i32 {
        if (self.opcode & mask) != 0 {
            return self.get_var();
        }
        self.fetch_script_word_signed()
    }

    pub fn set_result(&mut self, value: i32) {
        let v = self.result_var_number as u32;
        self.write_var(v, value);
    }

    pub fn jump_relative(&mut self, cond: bool) {
        let offset = self.fetch_script_word() as u16 as i16;
        if !cond {
            self.script_pointer = self.script_pointer.wrapping_add(offset as isize as usize);
        }
    }

    pub fn get_word_vararg(&mut self, ptr: &mut [i32]) -> i32 {
        for i in 0..NUM_SCRIPT_LOCAL {
            ptr[i] = 0;
        }

        let mut i = 0;
        loop {
            self.opcode = self.fetch_script_byte();
            if self.opcode == 0xFF {
                break;
            }
            ptr[i] = self.get_var_or_direct_word(PARAM_1);
            i += 1;
        }
        i as i32
    }

    pub fn o5_actor_follow_camera(&mut self) {
        let a = self.get_var_or_direct_byte(0x80);
        self.actor_follow_camera(a);
    }

    pub fn o5_animate_actor(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let anim = self.get_var_or_direct_byte(PARAM_2);

        // WORKAROUND bug #1265: This script calls animateCostume(86,255) and
        // animateCostume(31,255), with 86 and 31 being script numbers used as
        // (way out of range) actor numbers. This seems to be yet another script
        // bug which the original engine let slip by.
        // For more information about why this happens, see o5_getActorRoom().
        if !self.is_valid_actor(act) {
            return;
        }

        self.a_animate_actor(act as usize, anim);
    }

    pub fn o5_break_here(&mut self) {
        self.update_script_ptr();
        self.current_script = 0xFF;
    }

    pub fn o5_decrement(&mut self) {
        self.get_result_pos();
        let v = self.result_var_number as u32;
        let r = self.read_var(v).wrapping_sub(1);
        self.set_result(r);
    }

    pub fn o5_delay_variable(&mut self) {
        assert!(self.current_script != 0xFF);
        let d = self.get_var();
        self.vm.slot[self.current_script as usize].delay = d;
        self.vm.slot[self.current_script as usize].status = SS_PAUSED;
        self.o5_break_here();
    }

    pub fn o5_face_actor(&mut self) {
        let act = self.get_var_or_direct_byte(PARAM_1);
        let obj = self.get_var_or_direct_word(PARAM_2);
        if let Some(a) = self.deref_actor_safe(act) {
            self.a_face_to_object(a, obj);
        }
    }

    pub fn o5_get_actor_costume(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let r = self.actors[a].costume as i32;
        self.set_result(r);
    }

    pub fn o5_get_actor_facing(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let f = self.a_get_facing(a);
        self.set_result(new_dir_to_old_dir(f));
    }

    pub fn o5_get_actor_moving(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);
        let a = self.deref_actor(act);
        let r = self.actors[a].moving as i32;
        self.set_result(r);
    }

    pub fn o5_get_actor_room(&mut self) {
        self.get_result_pos();
        let act = self.get_var_or_direct_byte(PARAM_1);

        // Sometimes this function is called with an invalid actor argument.
        // [...] We certainly can't allow that in our code, so we just set
        // the result to 0.
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }

        let r = self.actors[act as usize].room as i32;
        self.set_result(r);
    }

    pub fn o5_get_closest_obj_actor(&mut self) {
        // This code can't detect any actors farther away than 255 units
        // (pixels in newer games, characters in older ones.) But this is
        // perfectly OK, as it is exactly how the original behaved.

        let mut closest_obj = 0xFF;
        let mut closest_dist = 0xFF;

        self.get_result_pos();

        let act = self.get_var_or_direct_word(PARAM_1);
        let mut obj = var!(self, var_actor_range_max);

        loop {
            let dist = if self.mp_edna_unseen_by(act, obj) { 0xFF } else { self.get_obj_act_to_obj_act_dist(act, obj) };
            if dist < closest_dist {
                closest_dist = dist;
                closest_obj = obj;
            }
            obj -= 1;
            if !(obj >= var!(self, var_actor_range_min)) {
                break;
            }
        }

        self.set_result(closest_obj);
    }

    pub fn o5_get_dist(&mut self) {
        self.get_result_pos();

        let o1 = self.get_var_or_direct_word(PARAM_1);
        let o2 = self.get_var_or_direct_word(PARAM_2);

        let r = self.get_obj_act_to_obj_act_dist(o1, o2);

        self.set_result(r);
    }

    pub fn o5_get_object_owner(&mut self) {
        self.get_result_pos();
        let o = self.get_var_or_direct_word(PARAM_1);
        let r = self.get_owner(o);
        self.set_result(r);
    }

    pub fn o5_get_random_nr(&mut self) {
        self.get_result_pos();
        let max = self.get_var_or_direct_byte(PARAM_1);
        let rnd = self.rnd_get_random_number(max as u32) as i32;
        self.set_result(rnd);
    }

    pub fn o5_is_script_running(&mut self) {
        self.get_result_pos();
        let script_nr = self.get_var_or_direct_byte(PARAM_1);
        let r = self.is_script_running(script_nr) as i32;
        self.set_result(r);
    }

    pub fn o5_increment(&mut self) {
        self.get_result_pos();
        let v = self.result_var_number as u32;
        let r = self.read_var(v).wrapping_add(1);
        self.set_result(r);
    }

    pub fn o5_is_equal(&mut self) {
        let var = self.fetch_script_byte() as u32;
        let a = self.read_var(var) as i16;
        let b = self.get_var_or_direct_word(PARAM_1) as i16;

        self.jump_relative(b == a);
    }

    pub fn o5_is_not_equal(&mut self) {
        let a = self.get_var() as i16;
        let b = self.get_var_or_direct_word(PARAM_1) as i16;
        self.jump_relative(b != a);
    }

    pub fn o5_not_equal_zero(&mut self) {
        let a = self.get_var();

        self.jump_relative(a != 0);
    }

    pub fn o5_equal_zero(&mut self) {
        let a = self.get_var();

        self.jump_relative(a == 0);
    }

    pub fn o5_jump_relative(&mut self) {
        self.jump_relative(false);
    }

    pub fn o5_load_room(&mut self) {
        let room = self.get_var_or_direct_byte(PARAM_1);

        // For small header games, we only call startScene if the room
        // actually changed. This avoid unwanted (wrong) fades in Zak256
        // and others. OTOH, it seems to cause a problem in newer games.
        if room != self.current_room as i32 {
            self.start_scene(room, None, 0);
        }

        self.full_redraw = true;
    }

    pub fn o5_move(&mut self) {
        self.get_result_pos();
        let v = self.get_var_or_direct_word(PARAM_1);
        self.set_result(v);
    }

    pub fn o5_print(&mut self) {
        self.actor_to_print_str_for = self.get_var_or_direct_byte(PARAM_1) as u8;
        self.decode_parse_string();
    }

    pub fn o5_print_ego(&mut self) {
        self.actor_to_print_str_for = var!(self, var_ego) as u8;
        self.decode_parse_string();
    }

    pub fn o5_pseudo_room(&mut self) {
        let i = self.fetch_script_byte();
        loop {
            let j = self.fetch_script_byte();
            if j == 0 {
                break;
            }
            if j >= 0x80 {
                self.resource_mapper[(j & 0x7F) as usize] = i;
            }
        }
    }

    pub fn o5_set_object_name(&mut self) {
        let obj = self.get_var_or_direct_word(PARAM_1);
        self.set_object_name(obj);
    }

    pub fn o5_set_var_range(&mut self) {
        self.get_result_pos();
        let mut a = self.fetch_script_byte() as i32;
        loop {
            let b = if (self.opcode & 0x80) != 0 {
                self.fetch_script_word_signed()
            } else {
                self.fetch_script_byte() as i32
            };

            self.set_result(b);
            self.result_var_number += 1;
            a -= 1;
            if a == 0 {
                break;
            }
        }
    }

    pub fn o5_start_music(&mut self) {
        let s = self.get_var_or_direct_byte(PARAM_1);
        self.snd_start_sound(s);
    }

    pub fn o5_start_sound(&mut self) {
        let sound = self.get_var_or_direct_byte(PARAM_1);

        if self.var_music_timer != 0xFF {
            var!(self, var_music_timer) = 0;
        }
        self.snd_start_sound(sound);
    }

    pub fn o5_stop_music(&mut self) {
        if self.mp_leaving_live_room() {
            return;
        }
        self.snd_stop_all_sounds();
    }

    pub fn o5_stop_sound(&mut self) {
        let sound = self.get_var_or_direct_byte(PARAM_1);

        if self.mp_leaving_live_room() {
            return;
        }

        self.snd_stop_sound(sound);
    }

    pub fn o5_is_sound_running(&mut self) {
        self.get_result_pos();
        let mut snd = self.get_var_or_direct_byte(PARAM_1);
        if snd != 0 {
            snd = self.snd_is_sound_running(snd);
        }
        self.set_result(snd);
    }

    pub fn o5_stop_object_code(&mut self) {
        self.stop_object_code();
    }

    /// `ScummEngine_v5::walkActorToActor`
    pub fn walk_actor_to_actor(&mut self, actor: i32, to_actor: i32, mut dist: i32) {
        let a = self.deref_actor(actor);
        let to = self.deref_actor(to_actor);

        dist *= V12_X_MULTIPLIER;

        let mut x = self.a_get_pos(to).x as i32;
        let mut y = self.a_get_pos(to).y as i32;
        if x < self.a_get_pos(a).x as i32 {
            x += dist;
        } else {
            x -= dist;
        }

        x /= V12_X_MULTIPLIER;
        y /= V12_Y_MULTIPLIER;

        let abr = self.a_adjust_xy_to_be_in_box(a, x, y);
        x = abr.x as i32;
        y = abr.y as i32;

        self.a_start_walk_actor(a, x, y, -1);
    }

    pub fn o5_walk_actor_to_actor(&mut self) {
        let nr = self.get_var_or_direct_byte(PARAM_1);
        let nr2 = self.get_var_or_direct_byte(PARAM_2);
        let dist = self.fetch_script_byte() as i32;

        // We put a guard here, in case the scripts end up giving us
        // an invalid actor id (and FOA does that quite a lot)...
        if !self.is_valid_actor(nr) {
            return;
        }

        if !self.a_is_in_current_room(nr as usize) {
            return;
        }

        // Same as before...
        if !self.is_valid_actor(nr2) {
            return;
        }

        if !self.a_is_in_current_room(nr2 as usize) {
            return;
        }
        if self.mp_edna_held(nr as usize) {
            return;
        }

        self.walk_actor_to_actor(nr, nr2, dist);
    }

    pub fn o3_set_box_flags(&mut self) {
        let a = self.get_var_or_direct_byte(PARAM_1);
        let b = self.fetch_script_byte() as i32;
        self.set_box_flags(a, b);
    }

    /// Saving and loading games does not exist: loading and saving fail,
    /// no save file exists.
    pub fn o4_save_load_game(&mut self) {
        self.get_result_pos();
        let a = self.get_var_or_direct_byte(PARAM_1) as u8;
        let result: u8;

        self.main_menu_is_active = true;

        // Slot numbers in older games start with 0, in newer games with 1
        let _slot = (a & 0x1F).wrapping_add(1);
        self.opcode = a & 0xE0;

        match self.opcode {
            0x00 => {
                // Num slots available
                result = 100;
            }
            0x20 => {
                // Drive
                // 0 = ???
                // [1,2] = Disk drive [A:,B:]
                // 3 = Hard drive
                result = 3;
            }
            0x40 => {
                // load
                self.last_loaded_room = -1;
                result = 5; // Failed to load
            }
            0x80 => {
                // Save
                self.last_loaded_room = -1;
                result = 2; // Failed to save
            }
            0xC0 => {
                // Test if the save file exists
                result = 7; // Save file does not exist
            }
            _ => panic!("o4_saveLoadGame: unknown subopcode {}", self.opcode),
        }

        self.main_menu_is_active = false;

        self.set_result(result as i32);

        // Did the script move? Update its state!
        self.update_script_ptr();
        self.get_script_base_address();
        self.reset_script_pointer();
    }

    // -----------------------------------------------------------------------
    // vars.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine_v2::setupScummVars`
    pub fn setup_scumm_vars(&mut self) {
        self.var_ego = 0;
        self.var_camera_pos_x = 2;
        self.var_have_msg = 3;
        self.var_room = 4;
        self.var_override = 5;
        self.var_machine_speed = 6;
        self.var_charcount = 7;
        self.var_active_verb = 8;
        self.var_active_object1 = 9;
        self.var_active_object2 = 10;
        self.var_num_actor = 11;
        self.var_current_lights = 12;
        self.var_currentdrive = 13;
        self.var_music_timer = 17;
        self.var_verb_allowed = 18;
        self.var_actor_range_min = 19;
        self.var_actor_range_max = 20;
        self.var_cursorstate = 21;
        self.var_camera_min_x = 23;
        self.var_camera_max_x = 24;
        self.var_timer_next = 25;
        self.var_sentence_verb = 26;
        self.var_sentence_object1 = 27;
        self.var_sentence_object2 = 28;
        self.var_sentence_preposition = 29;
        self.var_virt_mouse_x = 30;
        self.var_virt_mouse_y = 31;
        self.var_click_area = 32;
        self.var_click_verb = 33;
        self.var_click_object = 35;
        self.var_room_resource = 36;
        self.var_last_sound = 37;
        self.var_backup_verb = 38;
        self.var_keypress = 39;
        self.var_cutsceneexit_key = 40;
        self.var_talk_actor = 41;
    }

    /// `ScummEngine_v2::resetScummVars`: only Zak sets anything.
    pub fn reset_scumm_vars(&mut self) {}

    // -----------------------------------------------------------------------
    // scumm.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine_v2::resetScumm` → `_v3` → `_v4` → `ScummEngine::resetScumm`.
    pub fn reset_scumm(&mut self) {
        // --- ScummEngine::resetScumm ---
        self.init_screens(16, 144);

        self.pal_manip_counter = 0;

        for i in 0..256 {
            self.room_palette[i] = i as u8;
        }

        self.reset_palette(true);
        // GF_16COLOR
        for i in 0..16 {
            self.shadow_palette[i] = i as u8;
        }

        // GF_OLD_BUNDLE
        self.load_charset(0);

        self.set_shake(0);
        self.cursor.animate = 1;

        // Allocate and Initialize actors
        // (`_sortedActors` has room for `_numActors + 40` entries: the extra
        // figures of a multiplayer game. It belongs to the actor module.)
        self.actors.clear();
        for i in 0..self.num_actors as i32 {
            self.actors.push(Actor::new(i));
            self.a_init_actor(i as usize, -1);
        }

        self.vm.num_nested_scripts = 0;
        self.vm.cut_scene_stack_pointer = 0;

        self.vm.cut_scene_ptr = [0; K_MAX_CUTSCENE_NUM];
        self.vm.cut_scene_data = [0; K_MAX_CUTSCENE_NUM];

        for i in 0..self.num_verbs as usize {
            let right = (self.screen_width - 1) as i16;
            let v = &mut self.verbs[i];
            v.verbid = 0;
            v.cur_rect.right = right;
            v.old_rect.left = -1;
            v.r#type = 0;
            v.color = 2;
            v.hicolor = 0;
            v.charset_nr = 1;
            v.curmode = 0;
            v.saveid = 0;
            v.center = false;
            v.key = 0;
        }

        self.camera.left_trigger = 10;
        self.camera.right_trigger = 30;
        self.camera.mode = 0;
        self.camera.follows = 0;

        self.virtscr[0].xstart = 0;

        self.mouse.x = 104;
        self.mouse.y = 56;

        self.encd_offs = 0;
        self.excd_offs = 0;

        self.current_script = 0xFF;
        self.sentence_num = 0;

        self.current_room = 0;
        self.num_objects_in_room = 0;
        self.actor_to_print_str_for = 0;

        self.charset_buf_pos = 0;
        self.have_msg = 0;
        self.have_actor_speech_msg = false;

        self.varwatch = -1;
        self.screen_start_strip = 0;

        self.default_text_speed = 6;
        self.talk_delay = 0;
        self.keep_text = false;
        self.next_left = 0;
        self.next_top = 0;

        self.current_cursor = 0;
        self.cursor.state = 0;
        self.user_put = 0;

        self.new_effect = 129;
        self.full_redraw = true;

        self.clear_draw_object_queue();

        for i in 0..6 {
            let right = (self.screen_width - 1) as i16;
            let d = &mut self.string[i].default;
            d.xpos = 2;
            d.ypos = 5;
            d.right = right;
            d.height = 0;
            d.color = 0xF;
            d.center = false;
            d.charset = 0;
        }

        // all keys are released
        for i in 0..512 {
            self.key_down_map[i] = false;
        }

        // --- ScummEngine_v4::resetScumm, ScummEngine_v3::resetScumm: nothing for this game ---

        // --- ScummEngine_v2::resetScumm ---
        self.init_v2_mouse_over();
        // Seems in V2 there was only a single room effect (iris),
        // so we set that here.
        self.switch_room_effect2 = 1;
        self.switch_room_effect = 5;

        self.inventory_offset = 0;
    }

    pub fn scumm_loop_update_scumm_vars(&mut self) {
        var!(self, var_camera_pos_x) = (self.camera.cur.x as i32) >> V12_X_SHIFT;
        var!(self, var_have_msg) = self.have_msg as i32;

        // We use shifts below instead of dividing by V12_X_MULTIPLIER resp.
        // V12_Y_MULTIPLIER to handle negative coordinates correctly.
        // This fixes e.g. bugs #2268 and #2777.
        var!(self, var_virt_mouse_x) = (self.virtual_mouse.x as i32) >> V12_X_SHIFT;
        var!(self, var_virt_mouse_y) = (self.virtual_mouse.y as i32) >> V12_Y_SHIFT;
    }

    pub fn scumm_loop_handle_drawing(&mut self) {
        if self.camera.cur != self.camera.last || self.bg_needs_redraw || self.full_redraw {
            // (_V0Delay._screenScroll is only read by the v0 engine.)
            self.redraw_bg_areas();
        }

        self.process_draw_que();
    }

    /// `ScummEngine_v5::scummLoop_handleActors`
    pub fn scumm_loop_handle_actors(&mut self) {
        self.set_actor_redraw_flags();
        self.reset_actor_bgs();

        if (self.get_current_lights() & LIGHTMODE_ROOM_LIGHTS_ON) == 0
            && (self.get_current_lights() & LIGHTMODE_FLASHLIGHT_ON) != 0
        {
            self.draw_flashlight();
            self.set_actor_redraw_flags();
        }

        self.process_actors();
    }

    pub fn scumm_loop_handle_effects(&mut self) {
        self.pal_manipulate();
        if self.do_effect {
            self.do_effect = false;
            let e = self.new_effect as i32;
            self.fade_in(e);
            self.clear_clicked_status();
        }
    }

    pub fn scumm_loop_handle_sound(&mut self) {
        self.snd_process_sound();
    }

    pub fn restart(&mut self) {
        // Reset some stuff
        self.current_room = 0;
        self.current_script = 0xFF;
        self.kill_all_scripts_except_current();

        self.set_shake(0);
        self.snd_stop_all_sounds();

        // Clear the script variables
        for i in 0..self.num_variables as usize {
            self.scumm_vars[i] = 0;
        }

        // Empty inventory
        for i in 1..self.num_global_objects {
            self.clear_owner_of(i);
        }

        self.read_index_file();

        // Reinit scumm variables
        self.reset_scumm();
        self.reset_scumm_vars();

        // Re-run bootscript
        self.run_bootscript();
    }

    pub fn run_bootscript(&mut self) {
        let mut args = [0i32; NUM_SCRIPT_LOCAL];

        args[0] = self.boot_param;

        self.run_script(1, false, false, Some(&args), 0);
    }
}
