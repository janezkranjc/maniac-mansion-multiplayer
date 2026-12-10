# costume.rs

Port of `costume.cpp`, `base-costume.cpp`, `costume.h`, `base-costume.h` for Maniac v2 DOS.

## Interface

- Loader (`self.costume_loader`): `cl_load_costume(id: i32)`, `cl_costume_decode_data(a: usize, frame: i32, usemask: u32)`,
  `cl_increase_anims(a: usize) -> bool`, `cl_increase_anim(a: usize, slot: i32) -> bool`, `cl_has_many_directions(id: i32) -> bool` (always false).
- Renderer (`self.costume_renderer`): `cr_set_palette(palette: &[u16])`, `cr_set_facing(a: usize)`, `cr_set_costume(costume: i32, shadow: i32)`,
  `cr_draw_costume(vs: usize, num_strips: i32, a: usize, draw_to_back_buf: bool) -> u8`, plus the protected ones
  (`cr_draw_limb`, `cr_paint_cel_byle_rle`, `cr_paint_cel_byle_rle_common`, `cr_byle_rle_decode`, `cr_skip_cel_lines`, `cr_mark_as_dirty`, `cr_clip_bounds_rect`).
- `is_costume_in_use(cost: i32) -> bool` (`ScummEngine::isCostumeInUse`, it lives in base-costume.cpp).
- `const Actor *a` / `Actor *a` parameters are the actor index `a: usize`; `const VirtScreen &vs` is the index into `self.virtscr` (`vs: usize`, the caller passes 0 = kMainVirtScreen).
- `cr_set_palette` takes a slice, so the caller must copy the actor's palette first
  (`let pal = self.actors[a].palette; self.cr_set_palette(&pal);`); at least 16 entries are read.
- The z-buffer field is `costume_renderer.zbuf` (C++ `_zbuf`), not `z_buf`. Other names: `actor_id`, `actor_x`, `actor_y`, `scale_x`, `scale_y`,
  `shadow_mode`, `shadow_table`, `draw_top`, `draw_bottom`, `palette_num`, `skip_limbs`, `actor_draw_vir_scr`, `clip_override`.
- This tree calls the old `mainRoutine` `paintCelByleRLE` (+ `paintCelByleRLECommon` in the base class) and the old `proc3` `byleRLEDecode`; the Rust names follow the tree.

## Representation choices

- The C++ has two `ClassicCostumeLoader` objects: `_vm->_costumeLoader` and the renderer's `_loaded`. They are `self.costume_loader`
  and `self.costume_renderer.loaded`; the shared body of `loadCostume` is the private `cl_load_costume_state`.
  The `cl_*` functions work on `self.costume_loader` only (as in C++, `increaseAnims` relies on the caller having called `cl_load_costume`).
- Loader pointers are `Option<Ptr>` (`None` = the C++ null before the first load). `loadCostume` panics when the costume resource is not loaded (C++: null dereference).
- `_out` (a `Graphics::Surface` copy with a moved pixel pointer) is `costume_renderer.out: CostumeOut` = virtscreen index, front/back buffer flag,
  and the offset of pixel (0,0) in that buffer (`vs.xstart - (virtscr[0].xstart & 7)`). `ByleRLEData.dest_ptr` is an `isize` offset into that buffer,
  `ByleRLEData.mask_ptr` an `i32` offset into the mask storage.
- All access to foreign pixel/mask storage is in four small functions: `cr_out_read`, `cr_out_write`, `cr_get_mask_buffer`, `cr_mask_read`.
  Adapt those at integration if `VirtScreen.pixels/back_buf` or the mask storage look different (see costume.extern.rs).
  `cr_get_mask_buffer` inlines the one line of `ScummEngine::getMaskBuffer` (`(x + virtscr[0].xstart) / 8`) and calls `gdi_get_mask_buffer`.
- Reads and writes outside the buffers are ignored / read 0 instead of being undefined behaviour. The decoder only touches pixels and mask bytes
  after the bounds check, so this only matters if the buffers are smaller than the C++ ones.
- `byleRLEDecode`'s optional arguments (`actorHitX/Y`, `actorHitResult`, `xmap`) are AKOS-only and dropped.

## Left out

- NES, V0/C64, PC-Engine, Amiga, AKOS code, the Tentacle and Monkey 2 workarounds, `bigCostumeScaleTable` (akos.cpp), `SCUMM_OPTIMISED_CODE` (Atari only).
- Costume format 0x57 (the v1 character-cell format): the loader, `setPalette` and `drawLimb` header parsing are ported, but its codec
  `byleRLEDecode_C64` is not; `cr_paint_cel_byle_rle` panics if such a cel would actually be decoded. v2 costumes should all be 0x58.
- `loadCostume` keeps only the GF_OLD_BUNDLE path (`ptr -= 2`, one colour byte instead of a palette, `_numColors` = 1 or 0).
- `_shadowTable` is never set for this game (`Option<Vec<u8>>`, `None`). As in C++, an actor with `shadow_mode & 0x20` would need it: that panics here.
