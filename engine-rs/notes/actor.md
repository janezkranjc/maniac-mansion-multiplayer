# actor.rs

Port of `actor.cpp`, `actor.h`, `boxes.cpp`, `boxes.h` for Maniac Mansion v2 DOS.

## What a caller must know

- `Actor` is `Actor` + `Actor_v3` + `Actor_v2` in one struct (`step_x`, `step_threshold`,
  `facing_xy_ratio` are the v3 members). It is `Clone` and holds no references.
  `Actor::new(number)` is the C++ constructor only: call `a_init_actor(i, -1)` afterwards,
  as `resetScumm` does.
- Every `a_*` function takes the index into `self.actors`; wherever the C++ uses `_number`
  the code reads `self.actors[n].number`, so figures appended past 25 behave like the actor
  whose number they carry (class data, `VAR_EGO` test, `costume_renderer.actor_id`, names).
- Virtual methods are the `Actor_v2` version, with the base versions it calls folded in:
  `a_init_actor`, `a_walk_actor`, `a_actor_walk_step`, `a_remap_direction`,
  `a_adjust_xy_to_be_in_box`, `a_is_player`, `a_prepare_draw_actor_costume` (v2),
  `a_calc_movement_factor`, `a_setup_actor_scale` (v3).
- `kInvalidBox` is 255 (`kOldInvalidBox`). `AdjustBoxResult.box` is named `box_`.
- No `Box` type is defined, although the ownership table lists one: a public `Box` at the
  crate root would shadow `std::boxed::Box` in every module through `use crate::*`.
  `get_box_base_addr(box) -> Option<Ptr>` points at the 8 bytes of the v2 record
  (uy, ly, ulx, urx, llx, lrx, mask, flags).

## Overloads and changed signatures

- `putActor(x, y, room)` → `a_put_actor(n, x, y, room)`; `putActor()` → `a_put_actor_cur(n)`;
  `putActor(room)` → `a_put_actor_room(n, room)`; `putActor(x, y)` → `a_put_actor_xy(n, x, y)`.
- `ScummEngine::checkXYInBoxBounds(box, x, y)` → `check_xy_in_box_bounds`; the static five
  argument one in actor.cpp is the private `check_xy_in_box_bounds_dist` returning `(dist, destX, destY)`.
- `getClosestPtOnBox` and `getAngleFromPos` are free functions; the first keeps its out
  parameters (`&mut i16`) because the C++ leaves them untouched when nothing is near enough.
- `drawActorCostume(bool hitTestMode = false)` → `a_draw_actor_costume(n)` (hit test is v7).
- `prepareDrawActorCostume(bcr)` → `a_prepare_draw_actor_costume(n)`; the renderer is `self.costume_renderer`.
- `derefActor(id, msg)` → `deref_actor(id) -> usize` (panics), `derefActorSafe` → `Option<usize>`.
- `getActorName()` → `a_get_actor_name(n) -> Option<Ptr>`. A name from `mp_name_of` is wrapped
  in a `Ptr` of its own; reads past its end give 0, so it need not be zero terminated.
- `processActors` sorts a `Vec<usize>`; `mp_add_puppets` may push indices before the sort.
  The C++ `_sortedActors` array is not a field.

## Guesses about other modules (check when assembling)

- `run_script(script, freeze_resistant, recursive, Some(&args[..]))`: four arguments, local
  variables as `Option<&[i32]>` (25 values). Only reached with a walk or talk script, which v2
  scripts cannot set.
- `convert_message_to_string(msg, &mut buf, 512)`: `actor_talk` takes `self.charset_buffer`
  out with `std::mem::take`, passes it as the destination and puts it back, so
  `charset_buffer` must be a `Vec<u8>` of 512 bytes and the function must not read
  `self.charset_buffer` itself.
- `snd_start_sound(sound)` with one argument.
- `new_dir_to_old_dir` / `old_dir_to_new_dir` (util.cpp) are called as free functions.
- `cr_set_palette(&[u16; 256])`, `cr_draw_costume(0, num_strips, actor_index, draw_to_back_buf) -> u8`.
- `mp_mark_actor_moved(number)` and `mp_on_actor_talk()` are also called (hooks in
  `startWalkActor`, `putActor`, `actorTalk`), and `mp_is_room_viewed(room)` for
  `ScummEngine::mpIsRoomViewed`.

## Left out

- `Actor_v0`, `Actor_v7`, `ActorHE`, AKOS (`animateLimb`, `actorHitTest`, `remapActorPalette*`),
  save/load, `processUpperActors`, `resetV1ActorTalkColor`.
- Base and v3 versions of virtuals that `Actor_v2` overrides and never calls:
  `Actor::walkActor`, `Actor_v3::walkActor`, `Actor::actorWalkStep`, `Actor_v3::actorWalkStep`,
  `Actor::calcMovementFactor`, `Actor::remapDirection`, `Actor::adjustXYToBeInBox`
  (with `inBoxQuickReject`), `Actor::setupActorScale`, `Actor::isPlayer`,
  `Actor::findPathTowards`, `Actor_v3::findPathTowardsOld`, `getGates`.
- `createBoxMatrix`, `calcItineraryMatrix`, `areBoxesNeighbors`: only reached from
  `o5_matrixOps`, which is not in the v2 opcode table (and `areBoxesNeighbors` asserts version >= 3).
- Scale slots (`getScaleFromSlot`, `setScaleSlot`, `convertScaleTableToScaleSlot`, `setBoxScaleSlot`).
  `get_scale` and `get_box_scale` return 255, `set_box_scale` panics, as for version 2.
- `setTalkingActor`: the focus rectangle calls. The C++ indexes `_actors[i]` there for any
  `i != 255`; the port does not.

## Not literally the same

- `set_box_flags` copies the `RT_MATRIX` 2 resource, changes the flag byte and stores it with
  `res_set_data`, so `Ptr`s taken before the call keep the old bytes.
- Reads past the end of the box or matrix resources give 0 (`Ptr::at`) instead of stray memory.
- Division by zero (`speedy == 0` in `calcMovementFactor`) panics; nothing in v2 sets the walk speed.
