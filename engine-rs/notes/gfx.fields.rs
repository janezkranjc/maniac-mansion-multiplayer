// Scumm fields read or written by gfx.rs.

// --- owned by this module ---
pub gdi: Gdi, // = Gdi::new()
pub virtscr: Vec<VirtScreen>, // = vec![VirtScreen::new(); 4]   (_virtscr[4])
pub camera: CameraData, // = CameraData::new()
pub flashlight: Flashlight, // = Flashlight::new()   (x_strips 6, y_strips 4: the ScummEngine_v2 constructor)
pub text_surface: Surface, // = { let mut s = Surface::new(); s.create(320, 200); s }   (_textSurface; scumm.cpp creates it in init and then calls clearTextSurface())
pub screen: Vec<u8>, // = vec![0; 320 * 200]   the final 8 bit picture (stands in for the OSystem screen)
pub system_palette: [u8; 768], // = [0; 768]   the palette handed to the system by updatePalette
pub system_palette_dirty: bool, // = false
pub gfx_usage_bits: Vec<u32>, // = vec![0; 410 * 3]   (gfxUsageBits)
pub screen_b: u16, // = 0
pub screen_h: u16, // = 0
pub screen_top: i32, // = 0
pub screen_start_strip: i32, // = 0
pub screen_end_strip: i32, // = 0
pub force_banner_virt_screen: bool, // = false
pub room_palette: [u8; 256], // = [0; 256]
pub current_palette: [u8; 768], // = [0; 768]
pub shadow_palette: Vec<u8>, // = vec![0; 256]   not touched by gfx.rs (_shadowPalRemap is false in v2); listed because the palette state is this module's
pub pal_dirty_min: i32, // = 0
pub pal_dirty_max: i32, // = 0
pub palette_changed_counter: i32, // = 1
pub shake_enabled: bool, // = false
pub shake_frame: u32, // = 0
pub shake_next_tick: u32, // = 0
pub shake_tick_counter: u32, // = 0
pub disable_fade_in_effect: bool, // = false
pub message_banner_active: bool, // = false
pub post_gui_char_mask: bool, // = false

// --- other areas ---
pub shake_timer_rate: f64, // = 1193182.0 / 5041.0   (set by setTimerAndShakeFrequency: PIT_BASE_FREQUENCY / PIT_V2_4_DIVISOR)
pub screen_width: i32, // = 320
pub screen_height: i32, // = 200
pub room_width: i32, // = 0
pub room_height: i32, // = 0
pub room_resource: i32, // = 0
pub current_room: u8, // = 0
pub im00_offs: u32, // = 0   (_IM00_offs)
pub full_redraw: bool, // = false
pub bg_needs_redraw: bool, // = false
pub do_effect: bool, // = false
pub screen_effect_flag: bool, // = false
pub fast_mode: u8, // = 0
pub snap_scroll: bool, // = false
pub next_left: i32, // = 0
pub next_top: i32, // = 0
pub mouse: Point, // = Point::new(0, 0)
pub num_actors: i32, // = 25
pub actors: Vec<Actor>,
pub charset: CharsetRenderer,
pub string: [StringTab; 6],
pub scumm_vars: Vec<i32>, // = vec![0; 800]
pub var_camera_min_x: u8, // = 0xFF
pub var_camera_max_x: u8, // = 0xFF
pub var_camera_pos_x: u8, // = 0xFF
pub var_camera_fast_x: u8, // = 0xFF
pub var_scroll_script: u8, // = 0xFF
pub var_fade_delay: u8, // = 0xFF
pub var_current_lights: u8, // = 0xFF
