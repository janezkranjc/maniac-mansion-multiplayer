# Porting rules

This crate is a Rust port of the parts of ScummVM's SCUMM engine that one
game needs, plus the multiplayer host that was written on top of it
(`scummvm/engines/scumm/mp.cpp`). The C++ in `../scummvm/` (working tree, not
upstream: it contains our hooks) is the reference. The port must behave
**bit for bit** like it: it is checked by feeding both engines the same
commands and comparing every frame, every event and every piece of sound.
So this is a literal port. Do not redesign, tidy, "fix" or modernise
behaviour. Arithmetic must wrap, truncate and sign-extend exactly as the C++
does (`byte` is `u8`, `int` is `i32`, `int16` is `i16`, `uint16` is `u16`,
`uint` and `uint32` are `u32`; use `wrapping_*` and explicit `as` casts where
the C++ relies on overflow or narrowing).

## The one game

Only this configuration exists; leave every other branch out:

- `_game.id == GID_MANIAC`, `_game.version == 2`, `_game.heversion == 0`,
  `_game.platform == Common::kPlatformDOS`, English.
- `_game.features == 0xF0` = `GF_SMALL_HEADER | GF_USE_KEY | GF_SMALL_NAMES | GF_OLD_BUNDLE`
  (check the values in `detection.h`/`scumm.h`), not a demo, not Macintosh, not NES/C64/Apple, not FM-Towns.
- `_renderMode == Common::kRenderDefault` (EGA, 16 colours), 320x200.
- `_activeEnhancements == 7`: `kEnhGameBreakingBugFixes | kEnhMinorBugFixes | kEnhTextLocFixes`
  are on, every other enhancement is off (`enhancementEnabled(x)` is a constant for you).
- Music: `_sound->_musicType == MDT_PCJR`; the music engine is `Player_V2(this, mixer, true)`.
- `_numActors 25, _numVariables 800, _numGlobalObjects 780, _numInventory 80, _numVerbs 100`.
- `_useTalkAnims` false, `_bootParam` 0, copy protection screen disabled
  (`copy_protection` config is false), original GUI/save/load/pause/menus/debugger/
  text-to-speech/keymapper/event recorder: not present. Saving and loading games does not exist.
- The engine never runs its own `scummLoop`; the multiplayer host drives the pieces.
  `_mp` is always non-null.

When a C++ function has branches for other games, versions, platforms or
render modes, port only what this configuration reaches. If you are not sure
a branch is reachable, port it.

## Shape of the Rust code

- One struct, `Scumm`, holds the whole engine (it will be assembled from
  everybody's field lists; see "What you hand in"). Everything is single threaded.
- No `unsafe`, no external crates, must compile with Rust 1.76.
- `use crate::*;` at the top of your module: every module's public items and
  `prelude.rs` are re-exported at the crate root.
- `error(...)` becomes `panic!(...)`; `assert` stays `assert!`; `debug`/`debugC`/`warning` are dropped.

### Naming is mechanical — this is what lets the modules fit together

Several people port different files at the same time and cannot see each
other's work. Everything fits only if every name is derived from the C++
name by the same rule, so follow these exactly, for what you define **and**
for what you call:

| C++ | Rust |
|---|---|
| `ScummEngine` (and `_v0`.. `_v5` subclasses) member `_fooBar` | `self.foo_bar` |
| `ScummEngine*` method `fooBar(...)` | `impl Scumm { pub fn foo_bar(&mut self, ...) }` |
| opcode `o2_fooBar`, `o5_fooBar` | `fn o2_foo_bar`, `fn o5_foo_bar` |
| `VAR(VAR_EGO)` | `self.scumm_vars[self.var_ego as usize]` (`var_ego: u8`, `0xFF` when unset, `scumm_vars: Vec<i32>`) |
| `vm.slot[i].fooBar`, `vm.cutScenePtr[..]` | `self.vm.slot[i].foo_bar`, `self.vm.cut_scene_ptr[..]` |
| `_actors[n]`, `derefActor(n, "..")` | `self.actors[n as usize]` (`Vec<Actor>`; panic when out of range) |
| `derefActorSafe(n, "..")` | `self.deref_actor_safe(n: i32) -> Option<usize>` |
| `Actor`/`Actor_v2` field `_fooBar` | `self.actors[n].foo_bar` |
| `Actor`/`Actor_v2` method `a->fooBar(x)` | `self.a_foo_bar(n: usize, x)` — a method of `Scumm` taking the actor's index; **all** actor methods, also the trivial ones |
| `Gdi*` method / field | `self.gdi_foo_bar(...)` / `self.gdi.foo_bar` |
| `_virtscr[i]` | `self.virtscr[i]` (`VirtScreen` fields mirrored; its own small methods stay methods of `VirtScreen`) |
| `CharsetRenderer*` method / field (`_charset->`) | `self.charset_foo_bar(...)` / `self.charset.foo_bar` |
| `ClassicCostumeRenderer`/`BaseCostumeRenderer` (`_costumeRenderer->`) | `self.cr_foo_bar(...)` / `self.costume_renderer.foo_bar` |
| `ClassicCostumeLoader` (`_costumeLoader->`) | `self.cl_foo_bar(...)` / `self.costume_loader.foo_bar` |
| `Sound` (`_sound->`) | `self.snd_foo_bar(...)` / `self.sound.foo_bar` |
| `Player_V2`/`Player_V2Base` (`_musicEngine->`) | `self.music_foo_bar(...)` / `self.music.foo_bar` |
| `ResourceManager` (`_res->`) | `self.res_foo_bar(...)` / `self.res.foo_bar` |
| `MPHost` (`_mp->`, our hooks in the engine files) | `self.mp_foo_bar(...)` / `self.mp.foo_bar` |
| `_rnd.getRandomNumber(max)`, `getRandomNumberRng(a, b)` | `self.rnd_get_random_number(max: u32) -> u32`, `self.rnd_get_random_number_rng(a: u32, b: u32) -> u32` |
| `_system->getMillis()` | `self.get_millis() -> u32` |
| struct/class type `FooBar` | `FooBar`; its fields `_fooBar`/`fooBar` → `foo_bar` |
| enum value / `#define` `kFooBar`, `rtRoom`, `ssDead`, `WIO_ROOM`, `OF_OWNER_MASK` | `K_FOO_BAR`, `RT_ROOM`, `SS_DEAD`, `WIO_ROOM`, `OF_OWNER_MASK` |

Snake case splits at every capital and keeps digits attached to the word
before them: `getOBCDFromObject` → `get_obcd_from_object`, `drawStripV2` →
`draw_strip_v2`, `_egoPositioned` → `ego_positioned`, `scummLoop_handleDrawing`
→ `scumm_loop_handle_drawing`, `_string[0]` → `self.string[0]`, `_curVerbSlot` → `cur_verb_slot`.
A C++ overload set becomes several functions; keep the plain name for the
most used one, add a short suffix to the others and say so in your notes.

Constants: define the ones you need as **private** `const`s in your own
module (the same constant defined privately in two modules is fine). The
resource types (`RT_*`) come from the prelude. Parameter and return types of
functions mirror the C++ types (`int` → `i32`, `byte` → `u8`, `bool`, ...),
do not "improve" them to `usize`/`Option` except as this table says.

### Pointers

- `getResourceAddress(type, idx)` → `self.get_resource_address(type: i32, idx: i32) -> Option<ResData>`
  (`ResData = Rc<Vec<u8>>`, cheap to clone, immutable).
- A `byte *` that points into a resource is a `Ptr { data, off }` (see `prelude.rs`):
  functions that return such pointers (`getOBCDFromObject`, `findResource`-like helpers,
  `getObjOrActorName`, ...) return `Option<Ptr>`; functions that take one take `&Ptr` or `Ptr`.
- A `const byte *` argument that is just bytes to read (a message to print,
  a name) is `&[u8]`, zero terminated content included only if the C++ reads the terminator.
- Code that writes into a resource in place (object names, verbs, strings,
  inventory copies, box matrices...) builds the new bytes and stores them:
  `self.res_set_data(type: i32, idx: i32, data: Vec<u8>)`. `_res->createResource(type, idx, size)`
  followed by filling it becomes building a `Vec<u8>` and `self.res_create_resource(type, idx, data: Vec<u8>)`.
  `_res->nukeResource(type, idx)` → `self.res_nuke_resource(type, idx)`.
- Borrowing: never keep `&mut self.actors[n]` (or any long borrow of `self`)
  across a call to another `self.` method; index again, or copy the values you need.

## Who owns what

Each module ports the listed C++ files/functions completely (for the one
game) and **defines** the listed types with **all** the fields the C++
struct/class has that this game can touch — other modules will use fields you
may not use yourself, by the mechanical name.

| module (`src/…​.rs`) | C++ source | defines |
|---|---|---|
| `resource.rs` | `resource.cpp`, `resource_v2.cpp`, `resource_v3.cpp` (what v2 uses), `file.cpp` (`ScummFile`, the XOR key), `room.cpp`, `object.cpp`, `util.cpp` | `Res` (the `ResourceManager` state), `ObjectData`, `RoomHeader`-like data, everything in `object.h` |
| `gfx.rs` | `gfx.cpp` (v2: `GdiV2`, `Gdi`, virtual screens, `drawDirtyScreenParts`, `restoreBackground`, `redrawBGAreas`, flashlight, room strips, masks, `drawBox`, `drawStripToScreen`, `updateDirtyScreen`, screen effects that v2 can reach), `camera.cpp`, `palette.cpp` (what v2 EGA uses), `gfx.h` | `VirtScreen`, `Gdi`, `CameraData`, `StripTable`, `ColorCycle`-free palette state |
| `costume.rs` | `costume.cpp` (`ClassicCostumeLoader`, `ClassicCostumeRenderer`, including the v2/"old" paths and `proc3`/`procPCEngine`-free code), `base-costume.cpp`, `costume.h`, `base-costume.h` | `CostumeRenderer` (`self.costume_renderer`), `CostumeLoader` (`self.costume_loader`), `CostumeInfo` |
| `actor.rs` | `actor.cpp` (`Actor`, `Actor_v2`, `Actor_v3` walking code v2 inherits, and the `ScummEngine` actor functions in that file: `processActors`, `actorTalk`, `stopTalk`, `getActorFromPos`, `setTalkingActor`, `walkActors`, `playActorSounds`, `resetActorBgs`, `setActorRedrawFlags`, `showActors`, ...), `actor.h`, `boxes.cpp`, `boxes.h` | `Actor` (all fields of `Actor`, `Actor_v2`, `Actor_v3`, with `CostumeData` as `cost`, `ActorWalkData` as `walkdata`), `CostumeData`, `ActorWalkData`, `AdjustBoxResult`, `BoxCoords`, `Box` |
| `script.rs` | `script.cpp`, `script_v2.cpp`, the `o5_*` opcodes and helpers from `script_v5.cpp` that the v2 opcode table uses, `vars.cpp` (v2), and from `scumm.cpp`/`scumm_v2.h`/`scumm.h`: `resetScumm`/`resetScummVars`/`setupScummVars` (v2), the pieces of `scummLoop` (`scummLoop_updateScummVars`, `scummLoop_handleDrawing`, `scummLoop_handleActors`, `scummLoop_handleEffects`, `scummLoop_handleSound`), `decreaseScriptDelay`, `startManiac`, `runBootscript`, `startScene` callers | `ScriptSlot`, `NestedScript`, `VmState` (the `vm` struct), `SentenceTab` |
| `text.rs` | `charset.cpp` (`CharsetRendererV2`/`V3`/`Common` as v2 uses them) with the font from `charset-fontdata.cpp`, `string.cpp` (`CHARSET_1`, `drawString`, `printString`, `displayDialog`, `convertMessageToString`, `addMessageToStack`, ... as v2 reaches them), `verbs.cpp` (v2 user interface: verbs, sentence line, inventory, `checkExecVerbs`, `checkV2MouseOver`, `handleMouseOver`, `redrawV2Inventory`, `runInputScript`, `setVerbObject`...), `input.cpp` (`processInput`, `processKeyboard` for v2; the raw events come from the host, which fills `_mouse`, `_leftBtnPressed`, `_rightBtnPressed`, `_keyPressed`, `_mouseAndKeyboardStat`), `cursor.cpp` only the state v2 scripts set (nothing is drawn: the browser draws the pointer) | `CharsetRenderer` (`self.charset`), `StringTab`, `VerbSlot`, `TextObject` if used |
| `sound.rs` | `sound.cpp` (what v2 uses: the queue, `addSoundToQueue`, `processSound`, `isSoundRunning`, `stopSound`, `stopAllSounds`, `updateMusicTimer`...), `players/player_v2.cpp`, `players/player_v2base.cpp` and their headers, in PCjr mode. Instead of an audio stream, expose `pub fn music_read_buffer(&mut self, out: &mut [i16]) -> usize` that does exactly what `Player_V2::readBuffer` does (mono, the sample rate the C++ is created with in our host — see `mp.cpp` `emitAudio` and how the player is constructed) | `Sound` (`self.sound`), `Music` (`self.music`, the `Player_V2` state) |
| `mp.rs`, `core.rs`, `main.rs` | `mp.cpp`, `mp.h`, the process's input/output | `Scumm`, `Mp` — **not yours** unless assigned |

If a function you need lives in a file that is not yours, **call it by its
mechanical name and do not write it**. If a function is in your files, write
it even if you do not see who calls it (somebody else does).

## What you hand in

1. `engine-rs/src/<module>.rs` — your module. Fields of `Scumm` are **not**
   declared in it (you do declare your own types).
2. `engine-rs/notes/<module>.fields.rs` — every `Scumm` field your code reads
   or writes, one per line, as it should appear in the struct, with its
   initial value: `pub current_room: u8, // = 0`. Include fields that
   belong to somebody else's area if you touch them; duplicates between
   modules are merged later, so the name and type must follow the rules.
   For your own sub-structs (`gdi`, `charset`, `sound`, ...) give one line
   (`pub gdi: Gdi, // = Gdi::new()`) and provide the constructor.
3. `engine-rs/notes/<module>.extern.rs` — the signatures of every function
   you call but do not define, exactly as you call them
   (`fn get_object_index(&mut self, object: i32) -> i32;`), with a `//` note
   naming the C++ function when the name is not obvious, and the fields of
   other modules' types you rely on (`Actor.room: u8`, ...).
4. A short `engine-rs/notes/<module>.md`: anything a caller must know that the
   C++ does not make obvious (overload suffixes you chose, things left out and
   why, anything you could not port faithfully).

### Check your work compiles

Your module cannot compile alone. Make a scratch crate in the directory you
are given, copy `prelude.rs` into it, and add a `stubs.rs` holding a `Scumm`
struct with the fields from your `.fields.rs`, minimal stand-ins for other
modules' types, and the functions from your `.extern.rs` with `todo!()`
bodies. `cargo check` there must pass without errors before you finish, and
your three note files must match what the stubs needed. Do not put stubs in
`engine-rs/src/`.
