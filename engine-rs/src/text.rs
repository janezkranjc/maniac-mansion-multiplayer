//! Text, verbs, input and cursor state: the port of `charset.cpp`,
//! `string.cpp`, `verbs.cpp`, `input.cpp` and (state only) `cursor.cpp`
//! for Maniac Mansion v2 DOS. See `notes/text.md`.

use crate::*;

// gfx.h: VirtScreenNumber
const K_MAIN_VIRT_SCREEN: i32 = 0;
const K_VERB_VIRT_SCREEN: i32 = 2;

// verbs.cpp: indices into _mouseOverBoxesV2
const K_INVENTORY_UP_ARROW: usize = 4;
const K_INVENTORY_DOWN_ARROW: usize = 5;
const K_SENTENCE_LINE: usize = 6;

// verbs.h: ClickArea
const K_VERB_CLICK_AREA: i32 = 1;
const K_SCENE_CLICK_AREA: i32 = 2;
const K_INVENTORY_CLICK_AREA: i32 = 3;
const K_KEY_CLICK_AREA: i32 = 4;
const K_SENTENCE_CLICK_AREA: i32 = 5;

// verbs.h
#[allow(dead_code)]
const K_TEXT_VERB_TYPE: u8 = 0;
const K_IMAGE_VERB_TYPE: u8 = 1;

// scumm.h: UserStates
const USERSTATE_IFACE_SENTENCE: u16 = 0x20;
const USERSTATE_IFACE_INVENTORY: u16 = 0x40;
const USERSTATE_IFACE_VERBS: u16 = 0x80;

// scumm.h: mouse button and key states in _mouseAndKeyboardStat
const MBS_LEFT_CLICK: u16 = 0x8000;
const MBS_RIGHT_CLICK: u16 = 0x4000;
const MBS_MOUSE_MASK: u16 = MBS_LEFT_CLICK | MBS_RIGHT_CLICK;
const MBS_MAX_KEY: u16 = 0x0200;

// input.cpp: bits of _leftBtnPressed / _rightBtnPressed
#[allow(dead_code)]
const MS_DOWN: u8 = 1;
const MS_CLICKED: u8 = 2;

// sound.h
const DIGI_SND_MODE_SFX: i32 = 1;
const DIGI_SND_MODE_TALKIE: i32 = 2;

// scumm.h: WhereIsObject
const WIO_FLOBJECT: i32 = 4;

// object.h: FindObjectWhat
const FO_IMAGE_HEADER: u8 = 2;

// common/keyboard.h
const KEYCODE_INVALID: i32 = 0;
const KEYCODE_RETURN: i32 = 13;
const KEYCODE_ESCAPE: i32 = 27;
const KEYCODE_SPACE: i32 = 32;
const KEYCODE_R: i32 = 114;
const KEYCODE_UP: i32 = 273;
const KEYCODE_LEFT: i32 = 276;
const KEYCODE_F1: i32 = 282;
const KEYCODE_F4: i32 = 285;
const KEYCODE_F5: i32 = 286;
const KEYCODE_F8: i32 = 289;
const KEYCODE_F9: i32 = 290;
const KBD_CTRL: u8 = 1 << 0;
const KBD_STICKY: u8 = (1 << 4) | (1 << 5) | (1 << 6);

// charset-fontdata.cpp: englishCharsetDataV2, the font of the English
// version 2 games (128 glyphs of 8 rows, one byte per row).
static ENGLISH_CHARSET_DATA_V2: [u8; 1024] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x01, 0x03, 0x06, 0x0C, 0x18, 0x3E, 0x03, 0x00,
    0x80, 0xC0, 0x60, 0x30, 0x18, 0x7C, 0xC0, 0x00,
    0x00, 0x03, 0x3E, 0x18, 0x0C, 0x06, 0x03, 0x01,
    0x00, 0xC0, 0x7C, 0x18, 0x30, 0x60, 0xC0, 0x80,
    0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x03,
    0x03, 0x03, 0x03, 0x07, 0x07, 0x0F, 0x1F, 0x7F,
    0xE0, 0x80, 0x00, 0x00, 0x00, 0x00, 0x80, 0xE0,
    0x07, 0x01, 0x00, 0x00, 0x00, 0x00, 0x01, 0x07,
    0x00, 0x00, 0x00, 0x01, 0x03, 0x06, 0x0C, 0x18,
    0x00, 0x00, 0x00, 0x80, 0xC0, 0x60, 0x30, 0x18,
    0x18, 0x30, 0x60, 0xC0, 0x80, 0x00, 0x00, 0x00,
    0x18, 0x0C, 0x06, 0x03, 0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x1F, 0x1F, 0x18, 0x18, 0x18,
    0x00, 0x00, 0x00, 0xF8, 0xF8, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0xF8, 0xF8, 0x00, 0x00, 0x00,
    0x18, 0x18, 0x18, 0x1F, 0x1F, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x03, 0x07, 0x0C, 0x18, 0x18,
    0x00, 0x00, 0x00, 0xC0, 0xE0, 0x30, 0x18, 0x18,
    0x18, 0x18, 0x30, 0xE0, 0xC0, 0x00, 0x00, 0x00,
    0x18, 0x18, 0x0C, 0x07, 0x03, 0x00, 0x00, 0x00,
    0x18, 0x18, 0x18, 0x1F, 0x1F, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0xF8, 0xF8, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0xFF, 0xFF, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x18, 0x3C, 0x66, 0xC3, 0xC3, 0x66, 0x3C, 0x18,
    0x18, 0x3C, 0x7E, 0xFF, 0xFF, 0x7E, 0x3C, 0x18,
    0x18, 0x66, 0xC3, 0xDB, 0xDB, 0xC3, 0x66, 0x18,
    0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x18, 0x18, 0x18, 0x18, 0x00, 0x00, 0x18, 0x00,
    0x66, 0x66, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x66, 0x66, 0xFF, 0x66, 0xFF, 0x66, 0x66, 0x00,
    0x18, 0x3E, 0x58, 0x3C, 0x1A, 0x7C, 0x18, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x49, 0x49, 0x00,
    0x3C, 0x66, 0x3C, 0x38, 0x67, 0x66, 0x3F, 0x00,
    0x06, 0x0C, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00,
    0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00,
    0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00,
    0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30,
    0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00,
    0x00, 0x03, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x00,
    0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00,
    0x18, 0x18, 0x38, 0x18, 0x18, 0x18, 0x7E, 0x00,
    0x3C, 0x66, 0x06, 0x0C, 0x30, 0x60, 0x7E, 0x00,
    0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00,
    0x06, 0x0E, 0x1E, 0x66, 0x7F, 0x06, 0x06, 0x00,
    0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00,
    0x3C, 0x66, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00,
    0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x00,
    0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00,
    0x3C, 0x66, 0x66, 0x3E, 0x06, 0x66, 0x3C, 0x00,
    0x00, 0x00, 0x18, 0x00, 0x00, 0x18, 0x00, 0x00,
    0x00, 0x00, 0x18, 0x00, 0x00, 0x18, 0x18, 0x30,
    0x0E, 0x18, 0x30, 0x60, 0x30, 0x18, 0x0E, 0x00,
    0x7C, 0x82, 0xBA, 0xA2, 0xBA, 0x82, 0x7C, 0x00,
    0x70, 0x18, 0x0C, 0x06, 0x0C, 0x18, 0x70, 0x00,
    0x3C, 0x66, 0x06, 0x0C, 0x18, 0x00, 0x18, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x18, 0x3C, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00,
    0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00,
    0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00,
    0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00,
    0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00,
    0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00,
    0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3C, 0x00,
    0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00,
    0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00,
    0x1E, 0x0C, 0x0C, 0x0C, 0x0C, 0x6C, 0x38, 0x00,
    0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00,
    0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00,
    0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00,
    0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00,
    0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00,
    0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00,
    0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x0E, 0x00,
    0x7C, 0x66, 0x66, 0x7C, 0x78, 0x6C, 0x66, 0x00,
    0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00,
    0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00,
    0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00,
    0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00,
    0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00,
    0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00,
    0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00,
    0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00,
    0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00,
    0x0C, 0x12, 0x30, 0x7C, 0x30, 0x62, 0xFC, 0x00,
    0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0xDB, 0xDB, 0x00,
    0x00, 0x10, 0x30, 0x7F, 0x7F, 0x30, 0x10, 0x00,
    0x66, 0x66, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00,
    0x00, 0x60, 0x60, 0x7C, 0x66, 0x66, 0x7C, 0x00,
    0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00,
    0x00, 0x06, 0x06, 0x3E, 0x66, 0x66, 0x3E, 0x00,
    0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00,
    0x00, 0x0E, 0x18, 0x3E, 0x18, 0x18, 0x18, 0x00,
    0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x7C,
    0x00, 0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x00,
    0x00, 0x18, 0x00, 0x38, 0x18, 0x18, 0x3C, 0x00,
    0x00, 0x06, 0x00, 0x06, 0x06, 0x06, 0x06, 0x3C,
    0x00, 0x60, 0x60, 0x6C, 0x78, 0x6C, 0x66, 0x00,
    0x00, 0x38, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00,
    0x00, 0x00, 0x66, 0x7F, 0x7F, 0x6B, 0x63, 0x00,
    0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00,
    0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00,
    0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60,
    0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06,
    0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00,
    0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00,
    0x00, 0x18, 0x7E, 0x18, 0x18, 0x18, 0x0E, 0x00,
    0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00,
    0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00,
    0x00, 0x00, 0x63, 0x6B, 0x7F, 0x3E, 0x36, 0x00,
    0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00,
    0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x0C, 0x78,
    0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00,
    0x01, 0x03, 0x06, 0x6C, 0x78, 0x70, 0x60, 0x00,
    0x18, 0x3C, 0x7E, 0xFF, 0x18, 0x18, 0x18, 0x18,
    0x18, 0x18, 0x18, 0x18, 0xFF, 0x7E, 0x3C, 0x18,
    0x10, 0x30, 0x70, 0xFF, 0xFF, 0x70, 0x30, 0x10,
    0x08, 0x0C, 0x0E, 0xFF, 0xFF, 0x0E, 0x0C, 0x08,
];

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// `CharsetRendererCommon::ShadowType`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowType {
    KNoShadowType,
    KNormalShadowType,
    KHorizontalShadowType,
    KOutlineShadowType,
}

/// `CharsetRendererV2` (a `CharsetRendererV3` drawing the built-in 8x8 font)
/// together with its `CharsetRendererPC`/`Common`/`CharsetRenderer` bases.
#[derive(Clone, Debug)]
pub struct CharsetRenderer {
    // CharsetRenderer
    pub str: Rect,
    pub top: i32,
    pub left: i32,
    pub start_left: i32,
    pub right: i32,
    pub color: u8,
    pub center: bool,
    /// True if "removable" text is visible somewhere.
    pub has_mask: bool,
    /// Number of the virtual screen on which the text is visible.
    pub text_screen_id: i32,
    pub blit_also: bool,
    pub first_char: bool,
    pub disable_offs_x: bool,
    pub cur_id: i32,
    // CharsetRendererCommon
    pub font_ptr: &'static [u8],
    pub bits_per_pixel: i32,
    pub font_height: i32,
    pub num_chars: i32,
    pub shadow_color: u8,
    pub shadow_type: ShadowType,
    // CharsetRendererV3 (never set for the built-in font)
    pub width_table: Option<Ptr>,
    // CharsetRendererV2
    pub delete_font_ptr: bool,
}

impl CharsetRenderer {
    /// `CharsetRendererV2::CharsetRendererV2(vm, Common::EN_ANY)`
    pub fn new() -> CharsetRenderer {
        CharsetRenderer {
            str: Rect::default(),
            top: 0,
            left: 0,
            start_left: 0,
            right: 0,
            color: 0,
            center: false,
            has_mask: false,
            text_screen_id: K_MAIN_VIRT_SCREEN,
            blit_also: false,
            first_char: false,
            disable_offs_x: false,
            cur_id: 0,
            font_ptr: &ENGLISH_CHARSET_DATA_V2,
            bits_per_pixel: 0,
            font_height: 8,
            num_chars: 0,
            shadow_color: 0,
            shadow_type: ShadowType::KNoShadowType,
            width_table: None,
            delete_font_ptr: false,
        }
    }
}

impl Default for CharsetRenderer {
    fn default() -> CharsetRenderer {
        CharsetRenderer::new()
    }
}

/// `StringSlot`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StringSlot {
    pub xpos: i16,
    pub ypos: i16,
    pub right: i16,
    pub height: i16,
    pub color: u8,
    pub charset: u8,
    pub center: bool,
    pub overhead: bool,
    pub no_talk_anim: bool,
    pub wrapping: bool,
}

/// `StringTab`: a `StringSlot` (the C++ base class, flattened) plus its
/// default values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StringTab {
    pub xpos: i16,
    pub ypos: i16,
    pub right: i16,
    pub height: i16,
    pub color: u8,
    pub charset: u8,
    pub center: bool,
    pub overhead: bool,
    pub no_talk_anim: bool,
    pub wrapping: bool,
    pub default: StringSlot,
}

impl StringTab {
    pub fn save_default(&mut self) {
        self.default = StringSlot {
            xpos: self.xpos,
            ypos: self.ypos,
            right: self.right,
            height: self.height,
            color: self.color,
            charset: self.charset,
            center: self.center,
            overhead: self.overhead,
            no_talk_anim: self.no_talk_anim,
            wrapping: self.wrapping,
        };
    }

    pub fn load_default(&mut self) {
        self.xpos = self.default.xpos;
        self.ypos = self.default.ypos;
        self.right = self.default.right;
        self.height = self.default.height;
        self.color = self.default.color;
        self.charset = self.default.charset;
        self.center = self.default.center;
        self.overhead = self.default.overhead;
        self.no_talk_anim = self.default.no_talk_anim;
        self.wrapping = self.default.wrapping;
    }
}

/// `VerbSlot`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerbSlot {
    pub cur_rect: Rect,
    pub old_rect: Rect,
    pub verbid: u16,
    pub color: u8,
    pub hicolor: u8,
    pub dimcolor: u8,
    pub bkcolor: u8,
    pub r#type: u8,
    pub charset_nr: u8,
    pub curmode: u8,
    pub saveid: u16,
    pub key: u8,
    pub center: bool,
    pub prep: u8,
    pub imgindex: u16,
    pub orig_left: i16,
}

/// `ScummEngine_v2::V2MouseoverBox`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct V2MouseoverBox {
    pub rect: Rect,
    pub color: u8,
    pub hicolor: u8,
}

/// `Common::KeyState`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyState {
    pub keycode: i32,
    pub ascii: u16,
    pub flags: u8,
}

impl KeyState {
    /// `Common::KeyState(KeyCode kc)`: the ascii value is the key code.
    pub fn new(keycode: i32) -> KeyState {
        KeyState { keycode, ascii: keycode as u16, flags: 0 }
    }

    pub fn reset(&mut self) {
        self.keycode = KEYCODE_INVALID;
        self.ascii = 0;
        self.flags = 0;
    }

    /// True if exactly the given non-sticky modifiers are held.
    pub fn has_flags(&self, f: u8) -> bool {
        f == (self.flags & !KBD_STICKY)
    }
}

/// The anonymous struct behind `ScummEngine::_cursor`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub hotspot_x: i32,
    pub hotspot_y: i32,
    pub width: i32,
    pub height: i32,
    pub animate: u8,
    pub animate_index: u8,
    pub state: i8,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The bytes of a C string: everything before the first 0.
fn cstr(d: &[u8]) -> &[u8] {
    match d.iter().position(|&b| b == 0) {
        Some(n) => &d[..n],
        None => d,
    }
}

/// `d[i]`, reading 0 past the end.
fn at(d: &[u8], i: usize) -> u8 {
    d.get(i).copied().unwrap_or(0)
}

/// A write through a `byte *` that may point outside the surface.
fn put(pixels: &mut [u8], i: isize, v: u8) {
    if i >= 0 {
        if let Some(p) = pixels.get_mut(i as usize) {
            *p = v;
        }
    }
}

/// `CharsetRendererPC::drawBits1`. `pixels`, `pitch` and `dest_h` describe
/// the destination surface; `x`, `y` are surface coordinates.
#[allow(clippy::too_many_arguments)]
pub fn charset_draw_bits1(
    cs: &CharsetRenderer,
    pixels: &mut [u8],
    pitch: i32,
    dest_h: i32,
    x: i32,
    y: i32,
    src: &[u8],
    draw_top: i32,
    width: i32,
    height: i32,
) {
    let mut x = x;
    let mut y = y;
    if cs.shadow_type == ShadowType::KOutlineShadowType {
        x += 1;
        y += 1;
    }

    let pitch_full = pitch as isize;
    let mut dst: isize = y as isize * pitch_full + x as isize;
    let mut bits: u8 = 0;
    let col = cs.color;
    let skip = pitch_full - width as isize;
    let mut dst2 = dst + pitch_full;
    let mut dst3 = dst - 1;
    let mut dst4 = dst - pitch_full;
    let mut prev_bits: u8 = 0;
    let mut left_shade_pixel = false;
    let mut s = 0usize;

    let mut yy = 0;
    while yy < height && yy + draw_top < dest_h {
        for xx in 0..width {
            if xx % 8 == 0 {
                prev_bits = !bits;
                bits = at(src, s);
                s += 1;
                left_shade_pixel = true;
            }
            let mask = 0x80u8 >> (xx % 8);
            if (bits & mask) != 0 && yy + draw_top >= 0 {
                match cs.shadow_type {
                    ShadowType::KNormalShadowType => {
                        put(pixels, dst2 + 1, cs.shadow_color);
                        put(pixels, dst + 1, cs.shadow_color);
                        put(pixels, dst2, cs.shadow_color);
                    }
                    ShadowType::KHorizontalShadowType => {
                        put(pixels, dst + 1, cs.shadow_color);
                    }
                    ShadowType::KOutlineShadowType => {
                        put(pixels, dst2 + 1, cs.shadow_color);
                        put(pixels, dst2, cs.shadow_color);
                        put(pixels, dst + 1, cs.shadow_color);
                        if left_shade_pixel {
                            put(pixels, dst3, cs.shadow_color);
                            left_shade_pixel = false;
                        }
                        if (prev_bits & mask) != 0 {
                            put(pixels, dst4, cs.shadow_color);
                        }
                    }
                    ShadowType::KNoShadowType => {}
                }
                put(pixels, dst, col);
            } else if (bits & mask) == 0 {
                left_shade_pixel = true;
            }

            dst += 1;
            dst2 += 1;
            dst3 += 1;
            dst4 += 1;
        }

        dst += skip;
        dst2 += skip;
        dst3 += skip;
        dst4 += skip;
        yy += 1;
    }
}

impl Scumm {
    // -----------------------------------------------------------------------
    // charset.cpp
    // -----------------------------------------------------------------------

    /// `CharsetRendererV2::setCurID`: there is only the built-in font.
    pub fn charset_set_cur_id(&mut self, _id: i32) {}

    pub fn charset_get_cur_id(&self) -> i32 {
        self.charset.cur_id
    }

    /// `CharsetRendererCommon::getFontHeight`
    pub fn charset_get_font_height(&self) -> i32 {
        self.charset.font_height
    }

    pub fn charset_get_char_height(&self, _chr: u16) -> i32 {
        self.charset_get_font_height()
    }

    /// `CharsetRendererV2::getCharWidth`
    pub fn charset_get_char_width(&self, _chr: u16) -> i32 {
        8
    }

    /// `CharsetRendererV3::getDrawWidthIntern`
    pub fn charset_get_draw_width_intern(&self, chr: u16) -> i32 {
        self.charset_get_char_width(chr)
    }

    /// `CharsetRendererV3::getDrawHeightIntern`
    pub fn charset_get_draw_height_intern(&self, _chr: u16) -> i32 {
        8
    }

    /// `CharsetRendererPC::setShadowMode`
    pub fn charset_set_shadow_mode(&mut self, mode: ShadowType) {
        self.charset.shadow_color = 0;
        self.charset.shadow_type = mode;
    }

    /// `CharsetRendererV3::setColor`. The C++ default for the second
    /// argument is `false`.
    pub fn charset_set_color(&mut self, color: u8, _shadow_mode_special_flag: bool) {
        // _game.version >= 2 && (_game.features & GF_16COLOR)
        let mode = if (color & 0x80) != 0 { ShadowType::KNormalShadowType } else { ShadowType::KNoShadowType };
        self.charset.color = color & 0x0f;

        self.charset_set_shadow_mode(mode);

        self.charset_translate_color();
    }

    pub fn charset_get_color(&self) -> u8 {
        self.charset.color
    }

    /// `CharsetRenderer::translateColor`: nothing happens before version 3.
    pub fn charset_translate_color(&mut self) {}

    /// `CharsetRenderer::getStringWidth`
    pub fn charset_get_string_width(&self, arg: i32, text: &[u8]) -> i32 {
        let mut pos = 0usize;
        let mut width = 0;

        loop {
            let mut chr = at(text, pos) as i32;
            pos += 1;
            if chr == 0 {
                break;
            }

            if chr == '\n' as i32 || chr == '\r' as i32 {
                break;
            }

            if chr == '@' as i32 {
                continue;
            }
            if chr == 255 || chr == 254 {
                chr = at(text, pos) as i32;
                pos += 1;
                if chr == 3 {
                    // 'WAIT'
                    break;
                }
                if chr == 8 {
                    // 'Verb on next line'
                    if arg == 1 {
                        break;
                    }
                    loop {
                        let b = at(text, pos);
                        pos += 1;
                        if b != b' ' {
                            break;
                        }
                    }
                    continue;
                }
                if chr == 10 || chr == 21 || chr == 12 || chr == 13 {
                    pos += 2;
                    continue;
                }
                if chr == 9 || chr == 1 || chr == 2 {
                    // 'Newline'
                    break;
                }
                if chr == 14 {
                    // The charset change is a no-op for the built-in font.
                    pos += 2;
                    continue;
                }
            }

            width += self.charset_get_char_width(chr as u16);
        }

        width
    }

    /// The eight bytes of a glyph of the built-in font. The table has 128
    /// glyphs; the C++ reads past it for higher codes, here those are blank.
    fn charset_char_ptr(&self, chr: i32) -> [u8; 8] {
        let mut glyph = [0u8; 8];
        if chr >= 0 {
            let base = chr as usize * 8;
            for (i, g) in glyph.iter_mut().enumerate() {
                *g = at(self.charset.font_ptr, base + i);
            }
        }
        glyph
    }

    /// `CharsetRendererV3::printChar`
    pub fn charset_print_char(&mut self, chr: i32, ignore_charset_mask: bool) {
        let vs = match self.find_virt_screen(self.charset.top) {
            Some(vs) => vs,
            None => return,
        };

        if chr == '@' as i32 {
            return;
        }

        let char_ptr = self.charset_char_ptr(chr);
        let mut width = self.charset_get_draw_width_intern(chr as u16);
        let mut height = self.charset_get_draw_height_intern(chr as u16);

        let orig_width = width;
        let orig_height = height;

        // Clip at the right side (to avoid drawing "outside" the screen bounds).
        if self.charset.left + orig_width > self.charset.right + 1 {
            return;
        }

        if self.charset.shadow_type == ShadowType::KNormalShadowType {
            width += 1;
            height += 1;
        } else if self.charset.shadow_type == ShadowType::KOutlineShadowType {
            width += 2;
            height += 2;
        }

        if self.charset.first_char {
            self.charset.str.left = self.charset.left as i16;
            self.charset.str.top = self.charset.top as i16;
            self.charset.str.right = self.charset.left as i16;
            self.charset.str.bottom = self.charset.top as i16;
            self.charset.first_char = false;
        }

        let draw_top = self.charset.top - self.virtscr[vs].topline as i32;

        let left = self.charset.left;
        self.mark_rect_as_dirty(vs as i32, left, left + width, draw_top, draw_top + height, 0);

        if !ignore_charset_mask {
            self.charset.has_mask = true;
            self.charset.text_screen_id = vs as i32;
        }

        if ignore_charset_mask || !self.virtscr[vs].has_two_buffers {
            let x = self.charset.left + self.virtscr[vs].xstart as i32;
            let pitch = self.virtscr[vs].pitch as i32;
            let h = self.virtscr[vs].h as i32;
            charset_draw_bits1(
                &self.charset,
                &mut self.virtscr[vs].pixels,
                pitch,
                h,
                x,
                draw_top,
                &char_ptr,
                draw_top,
                orig_width,
                orig_height,
            );
        } else {
            // _textSurfaceMultiplier is 1
            let x = self.charset.left;
            let y = self.charset.top;
            let pitch = self.text_surface.pitch as i32;
            let h = self.text_surface.h as i32;
            charset_draw_bits1(
                &self.charset,
                &mut self.text_surface.pixels,
                pitch,
                h,
                x,
                y,
                &char_ptr,
                draw_top,
                orig_width,
                orig_height,
            );
        }

        if (self.charset.str.left as i32) > self.charset.left {
            self.charset.str.left = self.charset.left as i16;
        }

        self.charset.left += orig_width;

        if (self.charset.str.right as i32) < self.charset.left {
            self.charset.str.right = self.charset.left as i16;
            if self.charset.shadow_type != ShadowType::KNoShadowType {
                self.charset.str.right = self.charset.str.right.wrapping_add(1);
            }
        }

        if (self.charset.str.bottom as i32) < self.charset.top + height {
            self.charset.str.bottom = (self.charset.top + height) as i16;
        }
    }

    /// `CharsetRendererV3::drawChar`: draws a glyph into a surface given as
    /// its pixels, pitch and height.
    pub fn charset_draw_char(&mut self, chr: i32, pixels: &mut [u8], pitch: i32, h: i32, x: i32, y: i32) {
        let char_ptr = self.charset_char_ptr(chr);
        let width = self.charset_get_draw_width_intern(chr as u16);
        let height = self.charset_get_draw_height_intern(chr as u16);
        charset_draw_bits1(&self.charset, pixels, pitch, h, x, y, &char_ptr, y, width, height);
    }

    // -----------------------------------------------------------------------
    // string.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine::printString`
    pub fn print_string(&mut self, m: i32, msg: &[u8]) {
        match m {
            0 => self.actor_talk(msg),
            1 => self.draw_string(1, msg),
            2 => self.debug_message(msg),
            3 => self.show_message_dialog(msg),
            _ => {}
        }
    }

    /// `ScummEngine::debugMessage`
    pub fn debug_message(&mut self, msg: &[u8]) {
        let mut buffer = [0u8; 500];
        self.convert_message_to_string(msg, &mut buffer, 500);

        // With _debugMode the C++ only logs a message that is plain text.

        if buffer[0] == 0xFF && buffer[1] == 10 {
            let offset: u32 = buffer[2] as u32
                | (buffer[3] as u32) << 8
                | (buffer[6] as u32) << 16
                | (buffer[7] as u32) << 24;
            let length: u32 = buffer[10] as u32
                | (buffer[11] as u32) << 8
                | (buffer[14] as u32) << 16
                | (buffer[15] as u32) << 24;
            let channel = 0;

            self.snd_talk_sound(offset, length, DIGI_SND_MODE_SFX, channel);
        }
    }

    /// `ScummEngine::showMessageDialog`. The dialog itself (ScummVM's
    /// `InfoDialog`) does not exist here, so `VAR_KEYPRESS` is not set.
    pub fn show_message_dialog(&mut self, msg: &[u8]) {
        let mut buf = [0u8; 500];

        self.convert_message_to_string(msg, &mut buf, 500);

        if self.string[3].color == 0 {
            self.string[3].color = 4;
        }
    }

    /// `ScummEngine::handleNextCharsetCode`. `a` is the index of the talking
    /// actor, if there is one.
    pub fn handle_next_charset_code(&mut self, a: Option<usize>, code: &mut i32) -> bool {
        let mut c: i32 = 0;
        let mut end_loop = false;
        let mut buffer = self.charset_buf_pos as usize;
        while !end_loop {
            c = at(&self.charset_buffer, buffer) as i32;
            buffer += 1;
            if !(c == 0xFF || c == 0xFE) {
                break;
            }
            c = at(&self.charset_buffer, buffer) as i32;
            buffer += 1;

            match c {
                1 => {
                    c = 13; // new line
                    self.msg_count = self.screen_width as u8;
                    end_loop = true;
                }
                2 => {
                    self.have_msg = 0;
                    self.keep_text = true;
                    end_loop = true;
                }
                3 => {
                    self.have_msg = 0xFF;
                    self.keep_text = false;
                    self.msg_count = 0;
                    end_loop = true;
                }
                8 => {
                    // Ignore this code here. It works like code 1 (=newline)
                    // in verb texts, but is ignored in spoken text.
                }
                9 => {
                    let frme = at(&self.charset_buffer, buffer) as i32 | (at(&self.charset_buffer, buffer + 1) as i32) << 8;
                    buffer += 2;
                    if let Some(a) = a {
                        self.a_start_anim_actor(a, frme);
                    }
                }
                10 => {
                    // Note the similarity to the code in debug_message()
                    let b = &self.charset_buffer;
                    let digi_talkie_offset: u32 = at(b, buffer) as u32
                        | (at(b, buffer + 1) as u32) << 8
                        | (at(b, buffer + 4) as u32) << 16
                        | (at(b, buffer + 5) as u32) << 24;
                    let digi_talkie_length: u32 = at(b, buffer + 8) as u32
                        | (at(b, buffer + 9) as u32) << 8
                        | (at(b, buffer + 12) as u32) << 16
                        | (at(b, buffer + 13) as u32) << 24;
                    buffer += 14;
                    self.snd_talk_sound(digi_talkie_offset, digi_talkie_length, DIGI_SND_MODE_TALKIE, 0);
                    self.have_actor_speech_msg = false;
                }
                12 => {
                    let color = at(&self.charset_buffer, buffer) as i32 | (at(&self.charset_buffer, buffer + 1) as i32) << 8;
                    buffer += 2;
                    if color == 0xFF {
                        let cc = self.charset_color;
                        self.charset_set_color(cc, false);
                    } else {
                        self.charset_set_color(color as u8, false);
                    }
                }
                13 => {
                    buffer += 2;
                }
                14 => {
                    let oldy = self.charset_get_font_height();
                    let id = at(&self.charset_buffer, buffer) as i32;
                    buffer += 1;
                    self.charset_set_cur_id(id);
                    buffer += 2;
                    if self.charset_get_cur_id() != -1 {
                        let cur = self.charset_get_cur_id() as usize;
                        for i in 0..4 {
                            self.charset_color_map[i] = self.charset_data[cur][i];
                        }
                    }
                    self.next_top -= self.charset_get_font_height() - oldy;
                }
                _ => {
                    // We should never get here! Any invalid control code by
                    // this point has already been converted by a normal
                    // character to be displayed.
                    panic!("handleNextCharsetCode: invalid code {}", c);
                }
            }
        }
        self.charset_buf_pos = buffer as i32;
        *code = c;
        c != 2 && c != 3
    }

    /// `ScummEngine::newLine`
    pub fn new_line(&mut self) -> bool {
        self.next_left = self.string[0].xpos as i32;
        if self.charset.center {
            let pos = (self.charset_buf_pos.max(0) as usize).min(self.charset_buffer.len());
            let string_width = self.charset_get_string_width(0, &self.charset_buffer[pos..]);
            self.next_left -= string_width / 2;

            if self.next_left < 0 {
                self.next_left = 0;
            }
        }
        if self.string[0].height != 0 {
            self.next_top += self.string[0].height as i32;
        } else {
            self.next_top += self.charset_get_font_height();
        }

        true
    }

    /// `ScummEngine_v2::drawSentence`
    pub fn draw_sentence(&mut self) {
        let slot = self.get_verb_slot(self.scumm_vars[self.var_sentence_verb as usize], 0);

        if (self.user_state & USERSTATE_IFACE_SENTENCE) == 0 {
            return;
        }

        match self.get_resource_address(RT_VERB, slot) {
            Some(d) => self.sentence_buf = cstr(&d).to_vec(),
            None => return,
        }

        if self.scumm_vars[self.var_sentence_object1 as usize] > 0 {
            let obj = self.scumm_vars[self.var_sentence_object1 as usize];
            if let Some(temp) = self.get_obj_or_actor_name(obj) {
                self.sentence_buf.push(b' ');
                self.sentence_buf.extend_from_slice(cstr(temp.rest()));
            }
        }

        let prep = self.scumm_vars[self.var_sentence_preposition as usize];
        if 0 < prep && prep <= 4 {
            self.draw_preposition(prep);
        }

        if self.scumm_vars[self.var_sentence_object2 as usize] > 0 {
            let obj = self.scumm_vars[self.var_sentence_object2 as usize];
            if let Some(temp) = self.get_obj_or_actor_name(obj) {
                self.sentence_buf.push(b' ');
                self.sentence_buf.extend_from_slice(cstr(temp.rest()));
            }
        }

        let topline = self.virtscr[K_VERB_VIRT_SCREEN as usize].topline as i32;
        let w = self.virtscr[K_VERB_VIRT_SCREEN as usize].w as i32;

        self.string[2].charset = 1;
        self.string[2].ypos = topline as i16;
        self.string[2].xpos = 0;
        self.string[2].right = (w - 1) as i16;
        self.string[2].color = 13;

        // Maximum length of printable characters
        let max_chars = 40;
        let mut string: Vec<u8> = Vec::with_capacity(80);
        let mut len = 0;
        // Common::String::c_str(): the text ends at an embedded 0
        for &ch in cstr(&self.sentence_buf) {
            if ch != b'@' {
                len += 1;
            }
            if len > max_chars {
                break;
            }

            string.push(ch);
        }
        string.push(0);

        let mut sentenceline = Rect::default();
        sentenceline.top = topline as i16;
        sentenceline.bottom = (topline + 8) as i16;
        sentenceline.left = 0;
        sentenceline.right = (w - 1) as i16;
        self.restore_background(sentenceline, 0);

        self.draw_string(2, &string);
    }

    /// `ScummEngine::displayDialog` (called `CHARSET_1` in older sources)
    pub fn display_dialog(&mut self) {
        if self.have_msg == 0 {
            return;
        }

        let mut a: Option<usize> = None;
        if self.get_talking_actor() != 0xFF {
            let n = self.get_talking_actor();
            a = self.deref_actor_safe(n);
        }

        if a.is_some() && self.string[0].overhead {
            // The position of overhead text depends on VAR_V5_TALK_STRING_Y,
            // which version 2 does not have: the C++ fails in VAR() here.
            panic!("displayDialog: VAR_V5_TALK_STRING_Y is not defined in this game");
        }

        self.charset.top = self.string[0].ypos as i32 + self.screen_top;
        self.charset.left = self.string[0].xpos as i32;
        self.charset.start_left = self.charset.left;
        self.charset.right = self.string[0].right as i32;
        self.charset.center = self.string[0].center;
        let cc = self.charset_color;
        self.charset_set_color(cc, false);

        match a {
            Some(n) if self.actors[n].charset != 0 => {
                let id = self.actors[n].charset as i32;
                self.charset_set_cur_id(id);
            }
            _ => {
                let id = self.string[0].charset as i32;
                self.charset_set_cur_id(id);
            }
        }

        if self.talk_delay != 0 {
            return;
        }

        if self.have_msg == 1 {
            if (self.sound.digi_snd_mode as i32 & DIGI_SND_MODE_TALKIE) == 0 {
                self.stop_talk();
            }
            return;
        }

        if let Some(n) = a {
            if !self.string[0].no_talk_anim {
                let f = self.actors[n].talk_start_frame as i32;
                self.a_run_actor_talk_script(n, f);
                self.use_talk_anims = true;
            }
        }

        // VAR_DEFAULT_TALK_DELAY does not exist in version 2
        self.talk_delay = 60;

        if !self.keep_text {
            self.restore_charset_bg();
            self.msg_count = 0;
        } else {
            self.talk_delay =
                (self.talk_delay as i32 + self.msg_count as i32 * self.default_text_speed as i32) as i16;
        }

        if self.charset.center {
            let pos = (self.charset_buf_pos.max(0) as usize).min(self.charset_buffer.len());
            let string_width = self.charset_get_string_width(0, &self.charset_buffer[pos..]);
            self.next_left -= string_width / 2;

            if self.next_left < 0 {
                self.next_left = 0;
            }
        }

        self.charset.first_char = !self.keep_text;
        self.charset.disable_offs_x = self.charset.first_char;

        let mut c: i32 = 0;

        while self.handle_next_charset_code(a, &mut c) {
            if c == 0 {
                // End of text reached, set _haveMsg accordingly
                self.have_msg = 1;
                self.keep_text = false;
                self.msg_count = 0;
                break;
            }

            if c == 13 {
                if !self.new_line() {
                    break;
                }
                continue;
            }

            // Handle line breaks for V1-V2
            if self.next_left >= self.screen_width && !self.new_line() {
                break;
            }

            self.charset.left = self.next_left;
            self.charset.top = self.next_top;

            self.charset_print_char(c, false);
            self.msg_count = self.msg_count.wrapping_add(1);

            self.next_left = self.charset.left;
            self.next_top = self.charset.top;

            self.talk_delay = (self.talk_delay as i32 + self.default_text_speed as i32) as i16;
            let v = self.var_charcount as usize;
            self.scumm_vars[v] = self.scumm_vars[v].wrapping_add(1);
        }
    }

    /// `ScummEngine::countNumberOfWaits`
    pub fn count_number_of_waits(&mut self) -> i32 {
        let mut idx: i32 = 0;
        let mut num_waits = 0;

        if self.charset_buf_pos != 0 {
            loop {
                let cur_char = at(&self.charset_buffer, idx as usize);
                idx += 1;
                if cur_char == 0xFF || cur_char == 0xFE {
                    if at(&self.charset_buffer, idx as usize) == 3 {
                        num_waits += 1;
                    }
                    idx += 1;
                }
                if idx >= self.charset_buf_pos {
                    break;
                }
            }
        }

        num_waits
    }

    /// `ScummEngine::drawString`
    pub fn draw_string(&mut self, a: i32, msg: &[u8]) {
        let au = a as usize;
        let mut buf = [0u8; 270];

        self.convert_message_to_string(msg, &mut buf, 270);

        self.charset.top = self.string[au].ypos as i32 + self.screen_top;
        self.charset.left = self.string[au].xpos as i32;
        self.charset.start_left = self.charset.left;
        self.charset.right = self.string[au].right as i32;
        self.charset.center = self.string[au].center;
        let col = self.string[au].color;
        self.charset_set_color(col, false);
        self.charset.first_char = true;
        self.charset.disable_offs_x = true;
        let id = self.string[au].charset as i32;
        self.charset_set_cur_id(id);

        let shadow_mode_flag = self.find_virt_screen(self.charset.top) == Some(K_MAIN_VIRT_SCREEN as usize);

        let font_height = self.charset_get_font_height() as u8;

        if self.charset.center {
            self.charset.left -= self.charset_get_string_width(a, &buf) / 2;
        }

        if buf[0] == 0 {
            self.charset.str.left = self.charset.left as i16;
            self.charset.str.top = self.charset.top as i16;
            self.charset.str.right = self.charset.left as i16;
            self.charset.str.bottom = self.charset.top as i16;
        }

        let mut i = 0usize;
        loop {
            let c = at(&buf, i) as i32;
            i += 1;
            if c == 0 {
                break;
            }
            if c == 0xFF || c == 0xFE {
                let c = at(&buf, i) as i32;
                i += 1;
                match c {
                    9 | 10 | 13 | 14 => {
                        i += 2;
                    }
                    1 | 8 => {
                        if self.charset.center {
                            let rest = if i < buf.len() { &buf[i..] } else { &buf[..0] };
                            self.charset.left = self.charset.start_left - self.charset_get_string_width(a, rest);
                        } else {
                            self.charset.left = self.charset.start_left;
                        }
                        if self.string[0].height != 0 {
                            self.next_top += self.string[0].height as i32;
                        } else {
                            self.charset.top += font_height as i32;
                        }
                    }
                    12 => {
                        let color: u32 = at(&buf, i) as u32 + ((at(&buf, i + 1) as u32) << 8);
                        i += 2;
                        if color == 0xFF {
                            let col = self.string[au].color;
                            self.charset_set_color(col, shadow_mode_flag);
                        } else {
                            self.charset_set_color(color as u8, shadow_mode_flag);
                        }
                    }
                    _ => {}
                }
            } else {
                self.charset_print_char(c, true);
                self.charset.blit_also = false;
            }
        }

        if a == 0 {
            self.next_left = self.charset.left;
            self.next_top = self.charset.top;
        }

        self.string[au].xpos = self.charset.str.right;
    }

    /// `ScummEngine::convertMessageToString`. `msg` ends at its first 0 (or
    /// at the end of the slice); the result in `dst` is 0 terminated. Returns
    /// the number of bytes written, without the terminator.
    pub fn convert_message_to_string(&mut self, msg: &[u8], dst: &mut [u8], dst_size: i32) -> i32 {
        let mut num = 0usize;
        let mut d: i32 = 0;
        let end = dst_size;

        loop {
            let mut chr = at(msg, num);
            num += 1;
            if chr == 0 {
                break;
            }

            if chr == 0xFF {
                chr = at(msg, num);
                num += 1;

                if chr == 1 || chr == 2 || chr == 3 || chr == 8 {
                    // Simply copy these special codes
                    dst[d as usize] = 0xFF;
                    dst[d as usize + 1] = chr;
                    d += 2;
                } else {
                    let val = (at(msg, num) as u32 | (at(msg, num + 1) as u32) << 8) as i32;
                    match chr {
                        4 => {
                            d += self.convert_int_message(&mut dst[d as usize..], end - d, val);
                        }
                        5 => {
                            d += self.convert_verb_message(&mut dst[d as usize..], end - d, val);
                        }
                        6 => {
                            d += self.convert_name_message(&mut dst[d as usize..], end - d, val);
                        }
                        7 => {
                            d += self.convert_string_message(&mut dst[d as usize..], end - d, val);
                        }
                        9 | 10 | 12 | 13 | 14 => {
                            // Simply copy these special codes
                            dst[d as usize] = 0xFF;
                            dst[d as usize + 1] = chr;
                            dst[d as usize + 2] = at(msg, num);
                            dst[d as usize + 3] = at(msg, num + 1);
                            d += 4;
                        }
                        _ => {
                            // Invalid control code. Just ignore it and set
                            // the buffer index where it should be...
                            num = num.wrapping_sub(2);
                        }
                    }
                    num = num.wrapping_add(2);
                }
            } else if chr != b'@' {
                dst[d as usize] = chr;
                d += 1;
            }

            // Check for a buffer overflow
            if d >= end {
                panic!("convertMessageToString: buffer overflow");
            }
        }

        dst[d as usize] = 0;

        d
    }

    /// `ScummEngine::convertIntMessage`: `snprintf(dst, dstSize, "%d", readVar(var))`
    pub fn convert_int_message(&mut self, dst: &mut [u8], dst_size: i32, var: i32) -> i32 {
        let num = self.read_var(var as u32);
        let text = num.to_string();
        let bytes = text.as_bytes();
        if dst_size > 0 {
            let n = bytes.len().min(dst_size as usize - 1);
            dst[..n].copy_from_slice(&bytes[..n]);
            dst[n] = 0;
        }
        bytes.len() as i32
    }

    /// `ScummEngine::convertVerbMessage`
    pub fn convert_verb_message(&mut self, dst: &mut [u8], dst_size: i32, var: i32) -> i32 {
        let num = self.read_var(var as u32);
        if num != 0 {
            for k in 1..self.num_verbs {
                let vs = self.verbs[k as usize];
                if num == vs.verbid as i32 && vs.r#type == 0 && vs.saveid == 0 {
                    return match self.get_resource_address(RT_VERB, k) {
                        Some(ptr) => self.convert_message_to_string(&ptr, dst, dst_size),
                        None => 0,
                    };
                }
            }
        }
        0
    }

    /// `ScummEngine::convertNameMessage`
    pub fn convert_name_message(&mut self, dst: &mut [u8], dst_size: i32, var: i32) -> i32 {
        let num = self.read_var(var as u32);
        if num != 0 {
            if let Some(ptr) = self.get_obj_or_actor_name(num) {
                return self.convert_message_to_string(ptr.rest(), dst, dst_size);
            }
        }
        0
    }

    /// `ScummEngine::convertStringMessage`: in version 2 the string is a
    /// run of variables, one character each.
    pub fn convert_string_message(&mut self, dst: &mut [u8], _dst_size: i32, var: i32) -> i32 {
        let mut var = var;
        let mut i = 0;
        loop {
            let chr = self.scumm_vars[var as usize] as u8;
            var += 1;
            if chr == 0 {
                break;
            }
            if chr != b'@' {
                dst[i as usize] = chr;
                i += 1;
            }
        }

        i
    }

    /// `ScummEngine::initCharset`
    pub fn init_charset(&mut self, charsetno: i32) {
        if self.get_resource_address(RT_CHARSET, charsetno).is_none() {
            self.load_charset(charsetno);
        }

        self.string[0].default.charset = charsetno as u8;
        self.string[1].default.charset = charsetno as u8;

        self.charset_color_map = self.charset_data[charsetno as usize];
    }

    // -----------------------------------------------------------------------
    // verbs.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine_v2::initV2MouseOver`
    pub fn init_v2_mouse_over(&mut self) {
        self.hi_lite_color_verb_arrow = 14;
        self.hi_lite_color_inv_sentence = 14;

        let color: u8 = 13;
        let arrow_color: u8 = 1;

        self.mouse_over_box_v2 = -1;

        // Inventory items

        for i in 0..2usize {
            self.mouse_over_boxes_v2[2 * i].rect.left = 0;
            self.mouse_over_boxes_v2[2 * i].rect.right = 144;
            self.mouse_over_boxes_v2[2 * i].rect.top = 32 + 8 * i as i16;
            self.mouse_over_boxes_v2[2 * i].rect.bottom = self.mouse_over_boxes_v2[2 * i].rect.top + 8;

            self.mouse_over_boxes_v2[2 * i].color = color;
            self.mouse_over_boxes_v2[2 * i].hicolor = self.hi_lite_color_inv_sentence;

            self.mouse_over_boxes_v2[2 * i + 1].rect.left = 176;
            self.mouse_over_boxes_v2[2 * i + 1].rect.right = 320;
            self.mouse_over_boxes_v2[2 * i + 1].rect.top = self.mouse_over_boxes_v2[2 * i].rect.top;
            self.mouse_over_boxes_v2[2 * i + 1].rect.bottom = self.mouse_over_boxes_v2[2 * i].rect.bottom;

            self.mouse_over_boxes_v2[2 * i + 1].color = color;
            self.mouse_over_boxes_v2[2 * i + 1].hicolor = self.hi_lite_color_inv_sentence;
        }

        // Inventory arrows

        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].rect.left = 144;
        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].rect.right = 176;
        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].rect.top = 32;
        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].rect.bottom = 40;

        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].color = arrow_color;
        self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].hicolor = self.hi_lite_color_verb_arrow;

        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].rect.left = 144;
        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].rect.right = 176;
        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].rect.top = 40;
        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].rect.bottom = 48;

        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].color = arrow_color;
        self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].hicolor = self.hi_lite_color_verb_arrow;

        // Sentence line

        self.mouse_over_boxes_v2[K_SENTENCE_LINE].rect.left = 0;
        self.mouse_over_boxes_v2[K_SENTENCE_LINE].rect.right = 320;
        self.mouse_over_boxes_v2[K_SENTENCE_LINE].rect.top = 0;
        self.mouse_over_boxes_v2[K_SENTENCE_LINE].rect.bottom = 8;

        self.mouse_over_boxes_v2[K_SENTENCE_LINE].color = color;
        self.mouse_over_boxes_v2[K_SENTENCE_LINE].hicolor = self.hi_lite_color_inv_sentence;
    }

    /// Replaces colour `from` by `to` inside a mouse-over box on the verb screen.
    fn recolor_v2_mouse_over_box(&mut self, rect: Rect, from: u8, to: u8) {
        let vs = &mut self.virtscr[K_VERB_VIRT_SCREEN as usize];
        let pitch = vs.pitch as isize;
        // vs->getPixels(rect.left, rect.top)
        let mut dst: isize = vs.xstart as isize + rect.top as isize * pitch + rect.left as isize;

        let mut y = rect.height() as i32 - 1;
        while y >= 0 {
            let mut x = rect.width() as i32 - 1;
            while x >= 0 {
                let p = dst + x as isize;
                if p >= 0 {
                    if let Some(px) = vs.pixels.get_mut(p as usize) {
                        if *px == from {
                            *px = to;
                        }
                    }
                }
                x -= 1;
            }
            dst += pitch;
            y -= 1;
        }
    }

    /// `ScummEngine_v2::checkV2MouseOver`
    pub fn check_v2_mouse_over(&mut self, pos: Point) {
        let topline = self.virtscr[K_VERB_VIRT_SCREEN as usize].topline as i32;
        let mut new_box: i32 = -1;

        // Don't do anything unless the inventory is active
        if (self.user_state & USERSTATE_IFACE_INVENTORY) == 0 {
            self.mouse_over_box_v2 = -1;
            return;
        }

        if self.cursor.state > 0 {
            for i in 0..self.mouse_over_boxes_v2.len() {
                if self.mouse_over_boxes_v2[i].rect.contains(pos.x, (pos.y as i32 - topline) as i16) {
                    new_box = i as i32;
                    break;
                }
            }
        }

        if new_box != self.mouse_over_box_v2 as i32 {
            if self.mouse_over_box_v2 != -1 {
                let b = self.mouse_over_boxes_v2[self.mouse_over_box_v2 as usize];
                let rect = b.rect;

                // Remove highlight.
                self.recolor_v2_mouse_over_box(rect, b.hicolor, b.color);

                self.mark_rect_as_dirty(
                    K_VERB_VIRT_SCREEN,
                    rect.left as i32,
                    rect.right as i32,
                    rect.top as i32,
                    rect.bottom as i32,
                    0,
                );
            }

            if new_box != -1 {
                let b = self.mouse_over_boxes_v2[new_box as usize];
                let rect = b.rect;

                // Apply highlight
                self.recolor_v2_mouse_over_box(rect, b.color, b.hicolor);

                self.mark_rect_as_dirty(
                    K_VERB_VIRT_SCREEN,
                    rect.left as i32,
                    rect.right as i32,
                    rect.top as i32,
                    rect.bottom as i32,
                    0,
                );
            }

            self.mouse_over_box_v2 = new_box as i8;
        }
    }

    /// `ScummEngine_v2::checkV2Inventory`
    pub fn check_v2_inventory(&mut self, x: i32, y: i32) -> i32 {
        let inventory_area = 32;
        let mut object: i32;

        let y = y - self.virtscr[K_VERB_VIRT_SCREEN as usize].topline as i32;

        if y < inventory_area || (self.mouse_and_keyboard_stat & MBS_LEFT_CLICK) == 0 {
            return 0;
        }

        let ego = self.scumm_vars[self.var_ego as usize];

        if self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW].rect.contains(x as i16, y as i16) {
            if self.inventory_offset >= 2 {
                self.inventory_offset -= 2;
                self.redraw_v2_inventory();
            }
        } else if self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW].rect.contains(x as i16, y as i16)
            && self.inventory_offset as i32 + 4 < self.get_inventory_count(ego)
        {
            self.inventory_offset += 2;
            self.redraw_v2_inventory();
        }

        object = 0;
        while object < 4 {
            if self.mouse_over_boxes_v2[object as usize].rect.contains(x as i16, y as i16) {
                break;
            }
            object += 1;
        }

        if object >= 4 {
            return 0;
        }

        let ego = self.scumm_vars[self.var_ego as usize];
        self.find_inventory(ego, object + 1 + self.inventory_offset as i32)
    }

    /// `ScummEngine_v2::redrawV2Inventory`
    pub fn redraw_v2_inventory(&mut self) {
        let topline = self.virtscr[K_VERB_VIRT_SCREEN as usize].topline as i32;
        let vs_w = self.virtscr[K_VERB_VIRT_SCREEN as usize].w as i32;
        let vs_h = self.virtscr[K_VERB_VIRT_SCREEN as usize].h as i32;
        let inventory_area = 32;
        let max_chars = 18usize;

        self.mouse_over_box_v2 = -1;

        if (self.user_state & USERSTATE_IFACE_INVENTORY) == 0 {
            // Don't draw inventory unless active
            return;
        }

        // Clear on all invocations
        let mut inventory_box = Rect::default();
        inventory_box.top = (topline + inventory_area) as i16;
        inventory_box.bottom = (topline + vs_h) as i16;
        inventory_box.left = 0;
        inventory_box.right = vs_w as i16;
        self.restore_background(inventory_box, 0);

        self.string[1].charset = 1;

        let ego = self.scumm_vars[self.var_ego as usize];
        let inv_count = self.get_inventory_count(ego);
        let mut max_visible_inv = inv_count - self.inventory_offset as i32;
        if max_visible_inv > 4 {
            max_visible_inv = 4;
        }

        for i in 0..max_visible_inv {
            let ego = self.scumm_vars[self.var_ego as usize];
            let obj = self.find_inventory(ego, i + 1 + self.inventory_offset as i32);

            if obj == 0 {
                break;
            }

            let b = self.mouse_over_boxes_v2[i as usize];
            self.string[1].ypos = (b.rect.top as i32 + topline) as i16;
            self.string[1].xpos = b.rect.left;
            self.string[1].right = (b.rect.right as i32 - 1) as i16;
            self.string[1].color = b.color;

            let tmp = self.get_obj_or_actor_name(obj);
            let tmp = tmp.expect("redrawV2Inventory: object without a name");

            // Prevent inventory entries from overflowing by truncating the text
            let mut msg = [0u8; 20];
            for (j, &ch) in cstr(tmp.rest()).iter().take(max_chars).enumerate() {
                msg[j] = ch;
            }

            // Draw it
            self.draw_string(1, &msg);
        }

        // If necessary, draw "up" arrow
        if self.inventory_offset > 0 {
            let b = self.mouse_over_boxes_v2[K_INVENTORY_UP_ARROW];
            self.string[1].xpos = b.rect.left;
            self.string[1].ypos = (b.rect.top as i32 + topline) as i16;
            self.string[1].right = (b.rect.right as i32 - 1) as i16;
            self.string[1].color = b.color;
            self.draw_string(1, b" \x01\x02\0");
        }

        // If necessary, draw "down" arrow
        let ego = self.scumm_vars[self.var_ego as usize];
        if self.inventory_offset as i32 + 4 < self.get_inventory_count(ego) {
            let b = self.mouse_over_boxes_v2[K_INVENTORY_DOWN_ARROW];
            self.string[1].xpos = b.rect.left;
            self.string[1].ypos = (b.rect.top as i32 + topline) as i16;
            self.string[1].right = (b.rect.right as i32 - 1) as i16;
            self.string[1].color = b.color;
            self.draw_string(1, b" \x03\x04\0");
        }
    }

    /// `ScummEngine::redrawVerbs`
    pub fn redraw_verbs(&mut self) {
        if (self.user_state & USERSTATE_IFACE_VERBS) == 0 {
            // Don't draw verbs unless active
            return;
        }

        let mut verb = 0;
        if self.cursor.state > 0 {
            verb = self.find_verb_at_pos(self.mouse.x as i32, self.mouse.y as i32);
        }

        // Iterate over all verbs.
        // Note: This is the correct order. Do not change it!
        for i in 0..self.num_verbs {
            if i == verb && self.verbs[verb as usize].hicolor != 0 {
                self.draw_verb(i, 1);
            } else {
                self.draw_verb(i, 0);
            }
        }
        self.verb_mouse_over = verb as u16;
    }

    /// `ScummEngine_v2::handleMouseOver` (with `ScummEngine::handleMouseOver`)
    pub fn handle_mouse_over(&mut self, update_inventory: bool) {
        // ScummEngine::handleMouseOver
        if self.complete_screen_redraw {
            self.verb_mouse_over(0);
        } else if self.cursor.state > 0 {
            let verb = self.find_verb_at_pos(self.mouse.x as i32, self.mouse.y as i32);
            self.verb_mouse_over(verb);
        }

        if update_inventory {
            // FIXME/TODO: Reset and redraw the sentence line
            self.inventory_offset = 0;
        }
        if self.complete_screen_redraw || update_inventory {
            self.redraw_v2_inventory();
        }
        let mouse = self.mouse;
        self.check_v2_mouse_over(mouse);
    }

    /// `ScummEngine_v2::checkExecVerbs`
    pub fn check_exec_verbs(&mut self) {
        if self.user_put <= 0 || self.mouse_and_keyboard_stat == 0 {
            return;
        }

        if self.mouse_and_keyboard_stat < MBS_MAX_KEY {
            // Check keypresses
            for i in 1..self.num_verbs {
                let vs = self.verbs[i as usize];
                if vs.verbid != 0 && vs.saveid == 0 && vs.curmode == 1 && self.mouse_and_keyboard_stat == vs.key as u16
                {
                    // Trigger verb as if the user clicked it
                    self.run_input_script(K_VERB_CLICK_AREA, vs.verbid as i32, 1);
                    return;
                }
            }

            // Simulate inventory picking and scrolling keys
            let mut object: i32 = -1;

            match self.mouse_and_keyboard_stat {
                0x75 => {
                    // 'u': arrow up
                    if self.inventory_offset >= 2 {
                        self.inventory_offset -= 2;
                        self.redraw_v2_inventory();
                    }
                    return;
                }
                0x6A => {
                    // 'j': arrow down
                    let ego = self.scumm_vars[self.var_ego as usize];
                    if self.inventory_offset as i32 + 4 < self.get_inventory_count(ego) {
                        self.inventory_offset += 2;
                        self.redraw_v2_inventory();
                    }
                    return;
                }
                0x69 => object = 0, // 'i': object
                0x6F => object = 1, // 'o'
                0x6B => object = 2, // 'k'
                0x6C => object = 3, // 'l'
                _ => {}
            }

            if object != -1 {
                let ego = self.scumm_vars[self.var_ego as usize];
                object = self.find_inventory(ego, object + 1 + self.inventory_offset as i32);
                if object > 0 {
                    self.run_input_script(K_INVENTORY_CLICK_AREA, object, 0);
                }
                return;
            }

            // Generic keyboard input
            let stat = self.mouse_and_keyboard_stat as i32;
            self.run_input_script(K_KEY_CLICK_AREA, stat, 1);
        } else if (self.mouse_and_keyboard_stat & MBS_MOUSE_MASK) != 0 {
            let zone = self.find_virt_screen(self.mouse.y as i32);
            let code: i32 = if (self.mouse_and_keyboard_stat & MBS_LEFT_CLICK) != 0 { 1 } else { 2 };
            let inventory_area = 32;

            let zone = match zone {
                Some(z) => z,
                None => return,
            };
            let zone_number = zone as i32;
            let zone_topline = self.virtscr[zone].topline as i32;
            let mouse_x = self.mouse.x as i32;
            let mouse_y = self.mouse.y as i32;

            if zone_number == K_VERB_VIRT_SCREEN && mouse_y <= zone_topline + 8 {
                // Click into V2 sentence line
                self.run_input_script(K_SENTENCE_CLICK_AREA, 0, 0);
            } else if zone_number == K_VERB_VIRT_SCREEN && mouse_y >= zone_topline + inventory_area {
                // Click into V2 inventory
                let object = self.check_v2_inventory(mouse_x, mouse_y);
                if object > 0 {
                    self.run_input_script(K_INVENTORY_CLICK_AREA, object, 0);
                }
            } else {
                let over = self.find_verb_at_pos(mouse_x, mouse_y);
                if over != 0 {
                    // Verb was clicked
                    let verbid = self.verbs[over as usize].verbid as i32;
                    self.run_input_script(K_VERB_CLICK_AREA, verbid, code);
                } else {
                    // Scene was clicked
                    let area = if zone_number == K_MAIN_VIRT_SCREEN { K_SCENE_CLICK_AREA } else { K_VERB_CLICK_AREA };
                    self.run_input_script(area, 0, code);
                }
            }
        }
    }

    /// `ScummEngine::verbMouseOver`
    pub fn verb_mouse_over(&mut self, verb: i32) {
        // Don't do anything unless verbs are active
        if (self.user_state & USERSTATE_IFACE_VERBS) == 0 {
            return;
        }

        if self.verb_mouse_over as i32 != verb {
            if self.verbs[self.verb_mouse_over as usize].r#type != K_IMAGE_VERB_TYPE {
                let old = self.verb_mouse_over as i32;
                self.draw_verb(old, 0);
                self.verb_mouse_over = verb as u16;
            }

            if self.verbs[verb as usize].r#type != K_IMAGE_VERB_TYPE && self.verbs[verb as usize].hicolor != 0 {
                self.draw_verb(verb, 1);
                self.verb_mouse_over = verb as u16;
            }
        }
    }

    /// `ScummEngine::findVerbAtPos`
    pub fn find_verb_at_pos(&self, x: i32, y: i32) -> i32 {
        if self.num_verbs == 0 {
            return 0;
        }

        let mut i = self.num_verbs - 1;

        loop {
            let vs = &self.verbs[i as usize];
            let mut hit = !(vs.curmode != 1
                || vs.verbid == 0
                || vs.saveid != 0
                || y < vs.cur_rect.top as i32
                || y >= vs.cur_rect.bottom as i32);
            if hit {
                if vs.center {
                    if x < -(vs.cur_rect.right as i32 - 2 * vs.cur_rect.left as i32) || x >= vs.cur_rect.right as i32 {
                        hit = false;
                    }
                } else if x < vs.cur_rect.left as i32 || x >= vs.cur_rect.right as i32 {
                    hit = false;
                }
            }
            if hit {
                return i;
            }

            // } while (--vs, --i);
            i -= 1;
            if i <= 0 {
                break;
            }
        }

        0
    }

    /// `ScummEngine::drawVerb`. The text-to-speech argument of the C++ is gone.
    pub fn draw_verb(&mut self, verb: i32, mode: i32) {
        if verb == 0 {
            return;
        }

        let vu = verb as usize;
        let vs = self.verbs[vu];

        if vs.saveid == 0 && vs.curmode != 0 && vs.verbid != 0 {
            if vs.r#type == K_IMAGE_VERB_TYPE {
                // drawVerbBitmap(): image verbs are made by setVerbObject(),
                // which no version 2 opcode calls.
                panic!("drawVerb: image verbs do not exist in this game");
            }

            self.restore_verb_bg(verb);

            self.string[4].charset = vs.charset_nr;
            self.string[4].xpos = vs.cur_rect.left;
            self.string[4].ypos = vs.cur_rect.top;
            self.string[4].right = (self.screen_width - 1) as i16;
            self.string[4].center = vs.center;

            if vs.curmode == 2 {
                self.string[4].color = vs.dimcolor;
            } else if mode != 0 && vs.hicolor != 0 {
                self.string[4].color = vs.hicolor;
            } else {
                self.string[4].color = vs.color;
            }

            let msg = match self.get_resource_address(RT_VERB, verb) {
                Some(msg) => msg,
                None => return,
            };

            let tmp = self.charset.center;
            self.draw_string(4, &msg);
            self.charset.center = tmp;

            let size = self.get_resource_size(RT_VERB, verb);
            let left = self.verbs[vu].cur_rect.left as i32;
            self.verbs[vu].cur_rect.right = (left + (size - 1) * 8).min(self.screen_width) as i16;
            self.verbs[vu].cur_rect.bottom = self.charset.str.bottom;
            self.verbs[vu].old_rect = self.charset.str;
            self.charset.str.left = self.charset.str.right;
        } else {
            self.restore_verb_bg(verb);
        }
    }

    /// `ScummEngine::restoreVerbBG`
    pub fn restore_verb_bg(&mut self, verb: i32) {
        let vu = verb as usize;
        let col = self.verbs[vu].bkcolor;

        if self.verbs[vu].old_rect.left != -1 {
            let r = self.verbs[vu].old_rect;
            self.restore_background(r, col);
            self.verbs[vu].old_rect.left = -1;
        }
    }

    /// `ScummEngine::getVerbSlot`
    pub fn get_verb_slot(&self, id: i32, mode: i32) -> i32 {
        for i in 1..self.num_verbs {
            if self.verbs[i as usize].verbid as i32 == id && self.verbs[i as usize].saveid as i32 == mode {
                return i;
            }
        }
        0
    }

    /// `ScummEngine::killVerb`
    pub fn kill_verb(&mut self, slot: i32) {
        if slot == 0 {
            return;
        }

        let su = slot as usize;
        self.verbs[su].verbid = 0;
        self.verbs[su].curmode = 0;

        self.res_nuke_resource(RT_VERB, slot);

        if self.verbs[su].saveid == 0 {
            self.draw_verb(slot, 0);
            self.verb_mouse_over(0);
        }
        self.verbs[su].saveid = 0;
    }

    /// `ScummEngine::setVerbObject` (the `GF_OLD_BUNDLE` case)
    pub fn set_verb_object(&mut self, room: u32, object: u32, verb: u32) {
        if self.where_is_object(object as i32) == WIO_FLOBJECT {
            panic!("Can't grab verb image from flobject");
        }

        let mut i = self.num_local_objects - 1;
        while i > 0 {
            if self.objs[i as usize].obj_nr as u32 == object {
                let mut foir = FindObjectInRoom::default();
                self.find_object_in_room(&mut foir, FO_IMAGE_HEADER, object, room);
                let obim = foir.obim.clone().expect("setVerbObject: object image not found");
                let size = obim.le16(0) as usize;
                let mut ptr = vec![0u8; size + 2];
                let roomptr = self.get_resource_address(RT_ROOM, room as i32).expect("setVerbObject: room not loaded");
                let obcdptr = Ptr::new(roomptr, self.get_obcd_offs(object as i32) as usize);
                ptr[0] = obcdptr.at(9); // Width
                ptr[1] = obcdptr.at(15); // Height
                for j in 0..size {
                    ptr[2 + j] = obim.at(j);
                }
                self.res_create_resource(RT_VERB, verb as i32, ptr);
                return;
            }
            i -= 1;
        }
    }

    // -----------------------------------------------------------------------
    // input.cpp
    // -----------------------------------------------------------------------

    /// `ScummEngine::clearClickedStatus`
    pub fn clear_clicked_status(&mut self) {
        self.key_pressed.reset();

        self.mouse_and_keyboard_stat = 0;
        self.left_btn_pressed &= !MS_CLICKED;
        self.right_btn_pressed &= !MS_CLICKED;
    }

    /// `ScummEngine::processInput`
    pub fn process_input(&mut self) {
        let mut last_key_hit = self.key_pressed;
        self.key_pressed.reset();

        //
        // Clip the mouse coordinates, and compute _virtualMouse.x (and clip it, too)
        //
        if self.mouse.x < 0 {
            self.mouse.x = 0;
        }
        if self.mouse.x as i32 > self.screen_width - 1 {
            self.mouse.x = (self.screen_width - 1) as i16;
        }
        if self.mouse.y < 0 {
            self.mouse.y = 0;
        }
        if self.mouse.y as i32 > self.screen_height - 1 {
            self.mouse.y = (self.screen_height - 1) as i16;
        }

        let vs_xstart = self.virtscr[K_MAIN_VIRT_SCREEN as usize].xstart as i32;
        let vs_topline = self.virtscr[K_MAIN_VIRT_SCREEN as usize].topline as i32;
        let vs_h = self.virtscr[K_MAIN_VIRT_SCREEN as usize].h as i32;
        self.virtual_mouse.x = (self.mouse.x as i32 + vs_xstart) as i16;
        self.virtual_mouse.y = (self.mouse.y as i32 - vs_topline) as i16;

        if self.virtual_mouse.y < 0 {
            self.virtual_mouse.y = -1;
        }
        if self.virtual_mouse.y as i32 >= vs_h {
            self.virtual_mouse.y = -1;
        }

        //
        // Determine the mouse button state.
        //
        self.mouse_and_keyboard_stat = 0;

        if (self.right_btn_pressed & MS_CLICKED) != 0 {
            // Pressing right mouse button is treated as if you pressed
            // the cutscene exit key (ESC) in V0-V3 games.
            self.mouse_and_keyboard_stat = 0;
            last_key_hit = KeyState::new(KEYCODE_ESCAPE);
        } else if (self.left_btn_pressed & MS_CLICKED) != 0 {
            self.mouse_and_keyboard_stat = MBS_LEFT_CLICK;
        }

        self.left_btn_pressed &= !MS_CLICKED;
        self.right_btn_pressed &= !MS_CLICKED;

        if last_key_hit.ascii == 0 {
            return;
        }

        self.process_keyboard(last_key_hit);
    }

    /// `ScummEngine_v2::processKeyboard`
    pub fn process_keyboard(&mut self, last_key_hit: KeyState) {
        let mut last_key_hit = last_key_hit;

        // 'F4' is used to skip cutscenes in Maniac Mansion
        if last_key_hit.keycode == KEYCODE_F4 && last_key_hit.has_flags(0) {
            last_key_hit = KeyState::new(KEYCODE_ESCAPE);
        }

        // Fall back to default behavior
        self.process_keyboard_scumm(last_key_hit);

        if self.var_keypress != 0xFF && self.mouse_and_keyboard_stat != 0 {
            // Key Input
            let v = self.var_keypress as usize;
            if (315..=323).contains(&self.mouse_and_keyboard_stat) {
                // Convert F-Keys for V1/V2 games (they start at 1)
                self.scumm_vars[v] = self.mouse_and_keyboard_stat as i32 - 314;
            } else {
                self.scumm_vars[v] = self.mouse_and_keyboard_stat as i32;
            }
        }
    }

    /// `ScummEngine::processKeyboard`, the base class version. ScummVM's own
    /// dialogs (main menu, restart, pause, volume) do not exist: their keys
    /// are swallowed as in the C++, without the dialog.
    pub fn process_keyboard_scumm(&mut self, last_key_hit: KeyState) {
        // VAR_RESTART_KEY, VAR_PAUSE_KEY, VAR_TALKSTOP_KEY and VAR_MAINMENU_KEY
        // do not exist in version 2, so these keys are always enabled.
        let cutscene_exit_key_enabled =
            self.var_cutsceneexit_key == 0xFF || self.scumm_vars[self.var_cutsceneexit_key as usize] != 0;

        if last_key_hit.keycode == KEYCODE_F5 && last_key_hit.has_flags(0) {
            // openMainMenuDialog(): not present
        } else if last_key_hit.keycode == KEYCODE_F8 && last_key_hit.has_flags(0) {
            // confirmRestartDialog(): not present
        } else if last_key_hit.keycode == KEYCODE_SPACE && last_key_hit.has_flags(0) {
            // pauseGame(): not present
        } else if last_key_hit.ascii == '.' as u16 {
            self.talk_delay = 0;
            if (self.sound.digi_snd_mode as i32 & DIGI_SND_MODE_TALKIE) != 0 {
                self.stop_talk();
            }
        } else if cutscene_exit_key_enabled && (last_key_hit.keycode == KEYCODE_ESCAPE && last_key_hit.has_flags(0)) {
            self.abort_cutscene();

            if self.var_cutsceneexit_key != 0xFF {
                self.mouse_and_keyboard_stat = self.scumm_vars[self.var_cutsceneexit_key as usize] as u16;
            }
        } else if last_key_hit.keycode == KEYCODE_R && last_key_hit.has_flags(KBD_CTRL) {
            self.snap_scroll = !self.snap_scroll;
            // messageDialog(): not present; VAR_CAMERA_FAST_X does not exist
        } else if last_key_hit.ascii == '[' as u16 || last_key_hit.ascii == ']' as u16 {
            // Change music volume: a ScummVM dialog and setting, not present
        } else if last_key_hit.ascii == '-' as u16 || last_key_hit.ascii == '+' as u16 {
            // Change text speed
            if last_key_hit.ascii == '-' as u16 && self.default_text_speed > 0 {
                self.default_text_speed -= 1;
            } else if last_key_hit.ascii == '+' as u16 && self.default_text_speed < 9 {
                self.default_text_speed += 1;
            }

            // The dialog that displays the talk speed returns it unchanged
            // when no further key is pressed.

            // Save the new talkspeed value to ConfMan
            let speed = self.default_text_speed as i32;
            self.set_talk_speed(speed);

            // VAR_CHARINC does not exist
        } else {
            if last_key_hit.keycode >= KEYCODE_F1 && last_key_hit.keycode <= KEYCODE_F9 {
                self.mouse_and_keyboard_stat = (last_key_hit.keycode - KEYCODE_F1 + 315) as u16;
            } else if last_key_hit.keycode >= KEYCODE_UP && last_key_hit.keycode <= KEYCODE_LEFT {
                // Don't let pre-V7 game see arrow keys.
            } else {
                self.mouse_and_keyboard_stat = last_key_hit.ascii;
            }
        }

        // The original interpreters allowed the usage of the Enter key as a
        // substitute for left mouse click.
        if self.mouse_and_keyboard_stat == KEYCODE_RETURN as u16 && self.cursor.state > 0 {
            self.mouse_and_keyboard_stat = MBS_LEFT_CLICK;
        }
    }

    // -----------------------------------------------------------------------
    // cursor.cpp: nothing is drawn, only the state is kept
    // -----------------------------------------------------------------------

    /// `ScummEngine::updateCursor`: hands the cursor image to the backend.
    pub fn update_cursor(&mut self) {}

    /// `ScummEngine_v5::resetCursors`: only resets the images of the version 5
    /// cursors, which this game never shows.
    pub fn reset_cursors(&mut self) {}

    /// `ScummEngine_v5::animateCursor`
    pub fn animate_cursor(&mut self) {
        if self.cursor.animate != 0 {
            if (self.cursor.animate_index & 0x1) == 0 {
                let idx = ((self.cursor.animate_index >> 1) & 3) as i32;
                self.set_builtin_cursor(idx);
            }
            self.cursor.animate_index = self.cursor.animate_index.wrapping_add(1);
        }
    }

    /// `ScummEngine_v2::setBuiltinCursor`: the cross-hair, in the colour
    /// `default_cursor_colors[idx]`.
    pub fn set_builtin_cursor(&mut self, _idx: i32) {
        self.cursor.width = 23;
        self.cursor.height = 21;
        self.cursor.hotspot_x = 11;
        self.cursor.hotspot_y = 10;

        self.update_cursor();
    }

    /// `ScummEngine_v2::setSnailCursor`
    pub fn set_snail_cursor(&mut self) {
        self.cursor.width = 24;
        self.cursor.height = 21;
        self.cursor.hotspot_x = 11;
        self.cursor.hotspot_y = 10;

        self.update_cursor();
    }
}
