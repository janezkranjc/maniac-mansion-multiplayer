# gfx.rs

Ports gfx.cpp/gfx.h (GdiV2 path), camera.cpp (old camera), palette.cpp (EGA),
and usage_bits.cpp (nobody's row in the table, but only gfx-like code uses it:
`set_gfx_usage_bit`, `clear_gfx_usage_bit`, `test_gfx_usage_bit`,
`test_gfx_any_usage_bits`, `test_gfx_object_usage_bits`, `test_gfx_other_usage_bits`;
drop one copy if another module also wrote them).

## Storage: no rtBuffer resources

The C++ keeps screen memory in resources (rtBuffer 1..4 pixels, 5..8 back
buffers, 9 the mask buffer). Here they are plain `Vec`s:

- `self.virtscr[i].pixels`, `self.virtscr[i].back_buf` (empty = C++ null);
- `self.gdi.mask_buffer` (rtBuffer 9);
- `self.text_surface.pixels` (`Surface`, defined here: `w`, `h`: i16, `pitch`: i32,
  `create(w: i16, h: i16)`, `free()`, `get_base_ptr(x, y) -> usize`).

So `init_screens` nukes/creates no resources, and **the host's context swap
(`stealRes(rtBuffer, i)` / `memcpy(c.virtscr)` / `_roomStrips` in mp.cpp) must
move `virtscr` (pixels included), `gdi.mask_buffer`, `gdi.room_strips`,
`gdi.num_z_buffer`, `gdi.img_buf_offs` and `text_surface` instead of rtBuffer
resources.** `getResourceAddress(rtBuffer, 9)` elsewhere = `self.gdi.mask_buffer`.

Every C++ `byte *` into these buffers is an offset (`usize`, except the mask buffer):

- `VirtScreen::get_pixels(x, y)`, `get_back_pixels(x, y)` (same number; it never
  returns "null", test `back_buf.is_empty()`), `get_base_ptr(x, y)`;
- `self.get_mask_buffer(x, y, z)` / `self.gdi_get_mask_buffer(x, y, z)` → `i32` offset into
  `self.gdi.mask_buffer` (i32 because y, and so the result, may be negative before the
  caller adds to it); one row down is `+ self.gdi.num_strips`;
- `self.flashlight.buffer: Option<usize>` → offset into `virtscr[0].pixels`.

## Types and conventions

- `VirtScreen *` arguments/results are indices into `self.virtscr` (`usize`):
  `find_virt_screen(y) -> Option<usize>`, `draw_strip_to_screen(vs: usize, ..)`,
  `gdi_draw_bitmap(ptr: &Ptr, vs: usize, x, y, width, height, stripnr, numstrip, flag: u8)`.
- `VirtScreenNumber` values are `i32` (`VirtScreen.number`, `mark_rect_as_dirty(virt: i32, ..)`,
  `update_dirty_screen(slot: i32)`, `init_virt_screen(slot: i32, ..)`).
- `VirtScreen` field types mirror C++: `w`, `h`: i16; `pitch`: i32; `topline`, `xstart`: u16;
  `tdirty`, `bdirty`: [u16; 81].
- `Actor *` arguments are actor indices: `set_camera_follows(a: usize, set_camera: bool)`.
- Default arguments are always explicit: `mark_rect_as_dirty(.., dirtybit)` (0),
  `restore_background(rect, back_color)` (0), `set_camera_follows(a, false)`,
  `reset_palette(is_boot_up)`, `set_palette_from_table(ptr, numcolor, index)` (0).
- Overload: `markRectAsDirty(virt, const Rect &, dirtybit)` is `mark_rect_as_dirty_rect`.
- `gdi_room_changed(roomptr: &Ptr)`, `gdi_load_tiles(&Ptr)` (no-op),
  `gdi_remap_color_to_render_mode(col) -> u8` (identity), `gdi_set_transparent_color`,
  `gdi_enable_z_buffer`/`gdi_disable_z_buffer`, `gdi_reset_background(top, bottom, strip)`.
- `Flashlight` (`ScummEngine_v5::_flashlight`) is defined here; `clear_flashlight`, `draw_flashlight`.
- `self.screen` / `self.system_palette` / `self.system_palette_dirty` replace the OSystem.
  `draw_strip_to_screen` composites text surface over the virtual screen directly into
  `self.screen` (no `_compositeBuf`); `update_palette` copies the dirty range into `system_palette`.
- `_textSurfaceMultiplier` is 1 and not a field.

## Left out

- Everything GdiV2 overrides away: `Gdi::drawStrip`/`decompressBitmap`/`drawStripEGA`,
  `Gdi::decodeMask`/`decompressMaskImg(Or)`, `getZPlanes` (its result is unused by GdiV2).
- `scroll_effect` (v5/v6 screen effects 130..133) panics; `moveScreen`, `drawLine`, `drawPixel`
  (v5+ opcodes and the GUI only) are not there.
- `darkenPalette`, `setCurrentPalette`/`getPalettePtr`, `cyclePalette`, `palManipulateInit`,
  shadow palette code: only reachable from o5_roomOps / version >= 4. `pal_manipulate()` exists
  as a no-op (scummLoop_handleEffects calls it; `_palManipPalette` is never allocated).
- Shake: `set_shake`/`update_screen_shake_effect` keep the state, there is no shake offset.
- `fade_out` drops `suspendHotspots()` (Engine accessibility hook).
- postProcessDOSGraphics/ditherVGAtoEGA: identity in EGA default render mode.

## Not exactly the C++

- Out-of-buffer writes in `gdi_prepare_draw_bitmap` (memory corruption in C++, e.g. an
  object drawn below the room) are dropped; reads past a resource give 0 (`Ptr::at`).
  A mask run that keeps reading 64K past the resource panics instead of looping ~forever.
- `draw_strip_to_screen` / the 1x1 dissolve assert that the rectangle lies inside 320x200
  (the backend asserts the same).
- `transition_effect`/`dissolve_effect` call `wait_for_timer(n, true)` (scumm.cpp, not mine);
  with the host forcing `_switchRoomEffect* = 0` only `fade_in(0)`/`fade_in(129)`/`fade_out(0)` happen.
