# resource.rs

Port of `resource.cpp`, `resource_v2.cpp`, the v2-reachable parts of
`resource_v3.cpp`/`resource_v4.cpp`, `ScummFile` (`file_engine.cpp`),
`room.cpp`, `object.cpp`, `util.cpp`.

## Start-up order

Set `game_dir`, `num_actors` (25), `of_owner_room` (0x0F),
`resource_header_size` (4), then `res_set_heap_threshold(..)` and
`read_index_file()`. `read_index_file` runs `read_maxs` + `allocate_arrays`,
which (re)create `scumm_vars`, `bit_vars`, `verbs`, `objs`, `inventory`,
`new_names`, the owner/state/class tables and all resource directories.
The index of this game gives 780 objects, 61 rooms, 40 costumes, 179 scripts,
120 sounds.

## Things a caller must know

- `Res` is plain state; every `ResourceManager` method is `Scumm::res_*`.
  Directory entries are `self.res.types[RT_X as usize][idx]` (`.address:
  Option<ResData>`, `.size`, `.roomno`, `.roomoffs`, `.flags`, `.status`).
  `types[t]` is a `ResTypeData` that dereferences to `Vec<Resource>`
  (`.get(i)`, `.len()`; `.size()` as in C++).
- Resource ids are `ResId = uint16` in C++: every `idx: i32` is truncated
  with `as u16` before use, as the implicit conversion does.
- `res_create_resource(type, idx, data)`: as in C++ for version <= 2, an
  already loaded **sound, script or costume is not reallocated**; the new
  bytes are copied over the old buffer (old length kept). All other types are
  nuked and recreated with counter 1.
- `res_set_data(type, idx, data)` (not a C++ function) replaces the bytes
  and size, leaving lock/counter flags alone.
- `res_validate_resource(type, idx)` has no string argument.
- The C++ allocates `size + SAFETY_AREA` zeroed bytes; here the `Vec` has
  exactly `size` bytes and `Ptr::at` returns 0 past the end.
- `ScummFile` reads the whole file into memory. `open(dir, name)` tries the
  exact name, then a case-insensitive match. No sub-file support.
- `generate_filename` (from `metaengine.cpp`) is defined here: `"{:02}.LFL"`.
- `load_resource` panics with "Cannot read resource" for directory entries
  that run past the end of their file, like the C++ `error()`. The shipped
  index has such entries (script 134, sounds 2, 47, 48, 53).

## Overloads and changed signatures

- `getObjectXYPos(obj, x, y, dir, width)` -> `get_object_xy_pos(obj, &mut x, &mut y, &mut dir, &mut width)`
  (the plain name is the 5 argument overload, which is what script.rs calls)
- `getObjectXYPos(obj, x, y, dir)` -> `get_object_xy_pos_dir(obj, &mut x, &mut y, &mut dir)`
- `getObjectXYPos(obj, x, y)` -> `get_object_xy_pos_xy(obj, &mut x, &mut y)`
- C++ `int &` out-parameters are `&mut i32` (`get_object_or_actor_xy`,
  `get_object_or_actor_width`, `get_object_width`). As in C++, the width
  out-parameter of `getObjectXYPos` is never written.
- `getOBCDFromObject(obj, v0CheckInventory)` -> `get_obcd_from_object(obj)`
  (the flag only matters in V0).
- `resetRoomObject(od, room, searchptr)` -> `reset_room_object(od: usize, room: &Ptr)`,
  `od` being the index into `objs`.
- `startScene(room, a, objectNr)` -> `start_scene(room: i32, a: Option<usize>, object_nr: i32)`;
  `a` and `object_nr` are unused in V2.
- `loadPtrToResource(type, idx, ptr)` -> `load_ptr_to_resource(type, idx, source: Option<&[u8]>)`;
  `None` reads the string at the script pointer and advances it.
- `findObjectInRoom(fo, what, id, room)` keeps its shape; `FindObjectInRoom`
  holds `Option<Ptr>`s. An object that is not in the room leaves them `None`
  (C++: uninitialised), and `add_object_to_inventory` then panics.
- `ObjectData::OBIMoffset/OBCDoffset` are `obim_offset`/`obcd_offset`;
  `_ENCD_offs` etc. are `encd_offs`, `excd_offs`, `im00_offs`, `clut_offs`,
  `epal_offs`, `pals_offs`.
- `OF_OWNER_ROOM` is a C++ member variable, so it is the field `of_owner_room`.
- Free functions from `util.cpp`: `assert_range`, `new_dir_to_old_dir`,
  `old_dir_to_new_dir`, `to_simple_dir`, `from_simple_dir`, `normalize_angle`.
- Public constants: those of `object.h` and `resource.h`
  (`K_OBJECT_CLASS_*`, `K_OBJECT_STATE_*`, `FO_*`, `OF_*`,
  `RES_INVALID_OFFSET`, `K_*_RES_TYPE_MODE`) and `SEEK_SET/CUR/END`.
  `K_OBJECT_STATE_*` are `i32` (C++ enum ints); cast to `u8` for the state table.
  `WIO_*` and the rest are private.

## Maniac Mansion hacks ported

- `apply_workaround_if_needed`: script 44 of size 199 with byte 184 == 0 and
  MD5 `11adc9b47497b26ac2b9627e0982b3fe` gets byte 184 set to 1 ("Removing bad
  copy protection crack from keypad script"). MD5 is implemented in the
  module. The data in `mansiond/` is this cracked version: the patch fires.
- `get_state`: copy protection is off, so objects 182 and 193 get
  `kObjectStateIntrinsic` OR-ed into their state on every query.
- `start_scene`: the `_mp->roomVisibleElsewhere` hook
  (`mp_room_visible_elsewhere`) skips `hideActor`.

## Left out

- Everything for other games/versions: tagged-chunk room parsing
  (`setupRoomSubBlocks`/`resetRoomSubBlocks`/`resetRoomObjects`/`resetRoomObject`
  base versions), classic V0/V1 index, `readIndexBlock`, MI1/MI2/Zak/NES patches,
  HE and V6+ object code (blast objects, `getObjectImageCount`,
  `getDistanceBetween`), `nukeCharset`, sub-file/container handling.
- `dumpResource` (`_dumpScripts` is false), `resourceStats`, `scriptOverride`.
- `getHotspotPositions`/`createHotspotRenderer` (ScummVM accessibility overlay).
- `nukeArrays()` calls in `startScene`: a no-op when `heversion == 0`.
- `_roomVars`/`_numRoomVariables` (0 outside HE), `_insideCreateResource`
  (HE sound), `_V0Delay` counters in `markObjectRectAsDirty` (V0 timing only),
  the `_resourceAccessMutex`.
- `find_resource_data` exists but panics, as the C++ does for old bundle games.
- `find_resource`, `ResourceIterator`, `load_fl_object`, `nuke_fl_objects`,
  `find_fl_object_slot` are ported literally although no V2 opcode creates
  floating objects (`load_fl_object` assumes big-endian chunk headers the old
  bundle data does not have).

## Not sure about / could not port faithfully

- Shapes of other modules were first guessed, then aligned with the sibling
  sources once they appeared in `src/` (script.rs, gfx.rs, actor.rs, text.rs,
  sound.rs, mp.rs): `script_pointer: usize` + `script_org_pointer`,
  `res_str_len(Option<&[u8]>)`, `ScriptSlot.r#where`, 5 argument `run_script`,
  `gdi_draw_bitmap(&Ptr, vs: usize, ..)`, `gdi_room_changed(&Ptr)`. Only the
  scratch stubs were compiled, not the real siblings.
- Seen while aligning, not mine to fix: mp.rs reads `vm.slot[..].where_`
  while script.rs defines the field as `r#where`; mp.rs uses
  `K_OBJECT_STATE_INTRINSIC` (taken from this module, hence `i32` here while
  script.rs has a private `u8` copy) and `WIO_GLOBAL` without defining them;
  actor.rs calls `run_script` with 4 arguments, script.rs defines 5.
- Unchecked C++ array reads that are out of bounds become a panic, except
  the owner-table reads in `get_obcd_from_object`/`get_obcd_offs`, which
  read 0 for an out-of-range object number.
- `get_object_room` indexes the empty `object_room_table` (C++: null pointer);
  it panics if called. Nothing in V2 should call it.
- `ScummFile::read_uint16_le` etc. return 0 for bytes past the end of the file
  (C++: uninitialised), with `eos()` set.
