# script.rs

Port of `script.cpp`, `script_v2.cpp`, the `o5_*` / `o4_saveLoadGame` / `o3_setBoxFlags`
opcodes and helpers the v2 opcode table uses, `vars.cpp` (v2) and, from `scumm.cpp`:
`resetScumm` (v2 chain), `resetScummVars`, `scummLoop_updateScummVars`,
`scummLoop_handleDrawing`, `scummLoop_handleActors` (v5), `scummLoop_handleEffects`,
`scummLoop_handleSound`, `restart`, `runBootscript`, `mpIsRoomViewed`, plus
`currentScriptSlotIs` from `scumm.h`.

## What a caller must know

- **The script pointer.** `script_pointer: usize` is the offset into
  `script_org_pointer: Option<ResData>`; `_scriptPointer - _scriptOrgPointer` is just
  `script_pointer`. `_lastCodePtr` (a pointer to the resource manager's address slot) is
  `last_code_ptr: Option<(i32, i32)>` = (resource type, index). `refresh_script_pointer`
  compares `self.res.types[type][idx].address` with `script_org_pointer` by `Rc::ptr_eq`
  and calls `get_script_base_address` when they differ, as the C++ does when the
  resource moved. `resource.rs` currently guesses `script_pointer: Ptr`
  (`load_ptr_to_resource`): there it has to become
  `self.script_org_pointer` + `self.script_pointer` (offset), advancing with `+= len`.
- `res_str_len(src: &[u8])` is `resStrLen(src)` for a non-null pointer;
  `resStrLen(nullptr)` is `res_str_len_script()` (refreshes the script pointer first).
- `ScriptSlot.where` / `NestedScript.where` are named `where_` (keyword). `VerbSlot.type`
  is used as `r#type`, as text.rs defines it.
- `run_script(script, freeze_resistant, recursive, lvarptr: Option<&[i32]>, cycle: i32)`
  and `run_object_script(object, entry, freeze_resistant, recursive, vars: Option<&[i32]>, slot: i32, cycle: i32)`
  take **all** C++ arguments; pass `-1` / `0` for the defaulted `slot` / `cycle`. A `Some`
  slice must have at least 25 entries. (actor.rs calls `run_script` with four arguments and
  mp.rs with `&[]` instead of an `Option`: both need adjusting.)
- `VmState::new()` is the zeroed `vm`. `vm.slot`, `vm.localvar`, `vm.nest` are fixed arrays,
  `sentence` is `[SentenceTab; 6]`; all four types are `Clone` (and `Copy` except `VmState`).
- The constants of `script.h` are public (`NUM_SCRIPT_SLOT`, `NUM_SCRIPT_LOCAL`, `SS_DEAD`,
  `SS_PAUSED`, `SS_RUNNING`, `K_MAX_CUTSCENE_NUM`, `K_MAX_SCRIPT_NESTING*`,
  `K_SCRIPT_NUM_EXCD/ENCD`) plus `NUM_SENTENCE`; everything else is private.
- `execute_opcode(i)` is `setupOpcodes` + `executeOpcode`: one exhaustive `match` on the
  byte, generated from the C++ table.
- Virtual functions are the `ScummEngine_v2` version under the plain name: `read_var`,
  `write_var`, `get_var`, `get_result_pos`, `decode_parse_string`, `run_inventory_script`,
  `run_inventory_script_ex`, `run_input_script`, `reset_scumm`, `reset_scumm_vars`,
  `setup_scumm_vars`. `scumm_loop_handle_actors` is the `ScummEngine_v5` one.
- `run_input_script` is defined here (it lives in script.cpp, although the ownership
  table mentions it under text.rs). text.rs does not define it.
- `copy_script_string()` returns the bytes the C++ writes to `dst`.
- `get_word_vararg(ptr: &mut [i32])`: 25 entries.
- Multiplayer hooks are called exactly where the C++ has them, without the `if (_mp)`
  test: `mp_on_script_start`, `mp_intercept_object_script`, `mp_slot_visible`,
  `mp_slot_is_mine`, `mp_slot_in_freeze_scope`, `mp_is_booting`, `mp_slot_runs_now`,
  `mp_is_talk_verb`, `mp_on_talk_verb`, `mp_request_reset`, `mp_on_cutscene`,
  `mp_on_end_cutscene`, `mp_set_chain_parent`, `mp_room_visible_elsewhere`.
  `o2_restart` never calls `restart()`.
- Constructor-time state is in `script.fields.rs` as initial values
  (`resource_header_size` 4, `current_script` 0xFF, flashlight strips 6/4, all `var_*` 0xFF
  until `setup_scumm_vars`, `hi_lite_color_verb_arrow` 0x0E).
- `reset_scumm` needs `read_index_file` to have run (it indexes `verbs`, `shadow_palette`)
  and rebuilds `self.actors` with `Actor::new(i)` + `a_init_actor(i, -1)` for `num_actors`.

## Maniac Mansion workarounds ported

- `o2_startScript`: script 87 is not started while 88 or 89 run (bug #2524); script 155
  is not started when variable 120 is 1 (bug #4556).
- `stopScriptCommon`: room 4 / script 143 / object 157 power fix (bug #4112) and the
  room 26 exit script / script 116 hack (bug #1529).
- `o2_resourceRoutines`: sound 1 is not loaded from script 9.
- `o2_loadRoomWithEgo`: ego keeps its position when put into the new room.
- `getScriptBaseAddress`: a script whose resource is gone dies (bug #2028).

## Left out

- Every branch for other games, versions, platforms, HE, demo; `nukeArrays` is an empty
  function; `_scriptOverrides`; debug output and `_showStack` / `_hexdumpScripts`.
- `writeVar`: the sentence line click workaround (`kEnhRestoredContent`, off).
- `decodeParseString`: the French and v1 workarounds, demo colours.
- `o2_verbOps`: the TTS action argument of `drawVerb`; `o5_print`: `injectMISESpeech`.
- `startManiac` (DOTT only), `runQuitScript` (`VAR_QUIT_SCRIPT` is unset in v2),
  `terminateSaveMenuScript`, `scummLoop`, `scummLoop_handleSaveLoad`, `isUsingOriginalGUI`
  (the mixer muting in `scummLoop_handleSound`), `monkey1HermanNoteWorkaround`, all v0 code.
- `resetScumm`: `_lastSaveTime`, `_actionMap` (keymapper), `Actor::kInvalidBox`,
  the `_sortedActors` allocation (actor.rs sorts a local `Vec`).
- `scummLoop_handleDrawing`: `_V0Delay._screenScroll = true` (only read by v0).
- `scummLoop_updateScummVars`: the `_playback` (MI2 demo) calls.

## Unsure / not literally the same

- `o4_saveLoadGame`: saving and loading do not exist, so "load" answers 5 (failed),
  "save" answers 2 (failed) and "does the file exist" answers 7 (no). The C++ engine
  would really write a save file (answer 0) and find it afterwards (answer 6). The other
  two subopcodes (100 slots, drive 3) are as in C++.
- `o2_setObjPreposition` writes into the OBCD in place in C++. Here the resource that
  holds the object code (inventory copy, room, or floating object, found the way
  `getOBCDFromObject` finds it) is copied, changed and stored with `res_set_data`.
  If that resource is also the one the running script comes from, the next fetch sees a
  different `Rc` and calls `get_script_base_address` once more than the C++ would (same
  bytes, same offset; `get_resource_address` resets the usage counter one extra time).
- Reading the script past the end of its resource, or with no resource, gives 0 instead
  of stray memory.
- `VAR(x)` with an unset index (`0xFF`) asserts in C++; here it reads variable 255. Only
  the unreachable `beginCutscene` / `endCutscene` could do that.
- `vm.slot[_currentScript]` with `_currentScript == 0xFF` reads beyond the array in C++
  (`stopScriptCommon`, `o2_chainScript`, `endCutscene`); here it panics.
- `get_script_base_address`, inventory case: an object that is no longer in the
  inventory hits the `assert` before `get_resource_address` instead of after it.
- `snd_start_sound(sound)`: one argument (the HE ones dropped), as sound.rs defines it.
- `key_down_map` is cleared in `reset_scumm`, but no other module declares it.
