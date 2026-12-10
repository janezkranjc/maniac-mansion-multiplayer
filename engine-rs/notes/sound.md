# sound.rs

Port of `sound.cpp` (class `Sound`, v2 paths) and of `players/player_v2base.cpp`
+ `players/player_v2.cpp` (`Player_V2` with `pcjr == true`).

## Audio output: rate, stereo, volume

- `MUSIC_SAMPLE_RATE == 22050`. `Player_V2` takes `_sampleRate` from
  `_mixer->getOutputRate()`; the null backend builds `MixerImpl(22050, true, ...)`
  (`NullMixerManager::_outputRate = 22050`). Derived values: `_tick_len` 6123172,
  `_update_step` 6459, `_decay` 0x6400 (0xa000 squared once, because 22050 < 30000).
- **The C++ stream is stereo** (`isStereo()` is true). `music_read_buffer(out)` is
  `readBuffer(out, out.len())` exactly: it fills `out.len() / 2` frames of two equal
  samples and returns `out.len()`. `MPHost::emitAudio` asks for `frames * 2` samples
  and sends only the even ones (16 bit mono, rate 22050 in the header); the port of
  `emitAudio` must do the same: allocate `frames * 2`, take `out[2 * i]`.
  (PORTING.md says "mono": the *message* is mono, the read is not.)
- **Volume is 192, not 255.** The constructor does `setMusicVolume(255)`, but
  `ScummEngine::syncSoundSettings()` runs at the end of `init()` and passes
  `ConfMan.getInt("music_volume")`, whose registered default is 192 (the server's
  ini file does not set it, nothing is muted). Nobody owns `syncSoundSettings`, so
  `Music::new()` applies it itself (`MUSIC_VOLUME`); `Music::new_player(rate)` is
  the bare constructor. `_volumetable[0]` is 8192.
- The noise generator is the player's own LFSR (`music.rng`, preset 0x0f35); the
  engine RNG is not involved.

## Checked against the C++

The scratch crate has `cref/main.cpp`, which compiles the **unmodified**
`player_v2.cpp`/`player_v2base.cpp` against a few fake headers and runs all 59
sound resources of the game through it (each alone, then 4000 random
start/stop/stopAll steps on top of each other, read in irregular piece sizes,
with `getSoundStatus`/`getMusicTimer`/`_current_nr`/`_next_nr` logged). The Rust
test `tests/reference.rs` does the same through `snd_*`/`music_*` and compares:
10.2 million values, 8 million of them non-silent samples, no difference.
(Built on this machine only; the integer code has no platform dependence and the
only floating point is the volume table.)

## The mixer before the host pauses it — read this if audio phase differs

Until `MPHost::boot()` ends with `_mixer->pauseAll(true)`, the mixer is live:
every `OSystem_NULL::pollEvent()` calls `NullMixerManager::update(1)` →
`mixCallback(buf, 2048 bytes)` → the player is read for 512 frames (two
`readBuffer(_, 512)` calls from the rate converter). `pollEvent` is reached from
`parseEvents()`, i.e. from every turn of the loop in `waitForTimer()`, which the
screen effects (`transitionEffect`, `dissolveEffect`, ...) call while the boot
runs `scummLoop`. Each such read moves `_next_tick`, the oscillators, the low
pass level and a playing sound along. `waitForTimer` loops on wall-clock time,
so the number of reads during boot is not fixed in the C++ either.

- `music_mixer_callback()` models one such `mixCallback` (does nothing once
  `sound.mixer_paused` is set).
- The port of `vm->_mixer->pauseAll(true)` in `boot()` is `self.sound.mixer_paused = true`
  (`snd_pause_sounds` sets it too, as `Sound::pauseSounds` calls `pauseAll`).
- If the comparison harness needs identical audio, whoever ports `waitForTimer`
  has to decide how many callbacks to make during boot (and the C++ side has to
  be made deterministic there); I could not settle this from my files.

## Names and overloads

- `Sound::startSound` / `addSoundToQueue` have six defaulted HE parameters.
  `snd_start_sound(sound)` and `snd_add_sound_to_queue(sound)` are the plain
  one-argument forms; `snd_start_sound_ex` / `snd_add_sound_to_queue_ex` take all seven.
- `snd_talk_sound(offset, length, mode, channel)` always takes `channel` (default 0 in C++).
- `snd_start_talk_sound(offset, length, mode)` has no handle parameter.
- `snd_sound_kludge(list: &[i32], num: i32)`.
- Every `snd_*` / `music_*` method takes `&mut self`, also the C++ `const` ones.
- The synthesizer is implemented as methods of `Music` (`start_sound(nr, data)`,
  `stop_sound`, `stop_all_sounds`, `get_sound_status`, `get_music_timer`,
  `set_music_volume`, `chain_sound`, `chain_next_sound`, `clear_channel`,
  `next_tick`, `next_freqs`, `execute_cmd`, `read_buffer`, `generate_pcjr_samples`,
  `square_generator`, `low_pass_filter`); the `Scumm::music_*` wrappers follow the
  naming table. Extra wrappers: `music_get_rate()` (`getRate()`, used by `emitAudio`),
  `music_mixer_callback()` (see above).
- `ChannelInfo` is a union in C++ (`d` / `array[25]`): here `channels[i].d.<field>`
  plus `array_get(i)` / `array_set(i, v)`.
- `byte *_current_data`, `_next_data` are `Option<ResData>` (the player keeps the
  resource alive itself), `_retaddr` is `Option<Ptr>`.

## State added that is not a `Sound` member in C++

- `sound.current_cd_sound`, `sound.cd_sounds_paused`: `SoundCD::_currentCDSound` / `_soundsPaused`.
  `_currentCDSound` stays 0, which makes `isSoundRunning(0)` / `isSoundInUse(0)` return
  `pollCD()` == 0 before the queue is looked at; kept for that.
- `sound.mixer_paused`, `sound.mixer_player_channel`: the two facts about the mixer that
  can be observed. The player's stream sits on a permanent channel with sound id -1, so
  `isSoundRunning(-1)` is 1 until `stopSound(-1)` (`_mixer->stopID(-1)`) removes it.
- `sound.music_type` is initialised to `MDT_PCJR` (4) by `Sound::new()` (the C++ sets it in `setupMusic`).

## Left out, and why

- `triggerSound`: the `SBL ` and `SOUN` branches (no sound of the game has these
  tags; the test asserts it), CD triggers, Monkey Island workarounds.
- `processSfxQueues`: the mouth-sync / `stopTalk()` block. `_digiSndMode` only gets
  a bit inside `startTalkSound`, which returns at "SFX file not found" in this game,
  so the block cannot run. `snd_start_talk_sound` is therefore empty, `snd_setup_sound`
  too (`setupSfxFile` finds no file). `snd_talk_sound`, `snd_stop_talk_sound`,
  `snd_is_mouth_sync_off` are ported.
- `processSoundQueues`: the MIDI queue is walked and emptied, but there is no
  Towns player / iMUSE to give the commands to (as in the C++ for this game).
- `readSoundResource` / `readSoundResourceSmallHeader` (in `sound.cpp`): not reached;
  for an old-bundle v2 game `loadResource` reads sounds like any other resource.
- Speech timer, save/load, SE audio, `Player_V2::generateSpkSamples` (PC speaker), the mutex.
- `updateMusicTimer`: `VAR(VAR_MUSIC_TIMER) = getMusicTimer() * (1193182.0 / 5041.0) / 240.0`
  truncated to int; the timer frequency is a private constant here rather than a call to
  `getTimerFrequency()`.

## Not faithful (undefined behaviour in the C++)

None of these happen with the game's data (the reference comparison would show them):

- Table reads past the end (`note_lengths[opcode & 0x1f]` has 21 entries,
  `hull_offsets`, `freqmod_*`, `hulls`) read 0.
- `channel->array[n]` with `n >= 25` reaches into the following channels as in C++;
  past `_channels[4]` it reads 0 / drops the write.
- "ret from subroutine" with no earlier call panics (C++: null pointer).
- A return address taken in a sound that has since been replaced: C++ jumps into the old
  buffer and later stores a meaningless pointer difference; here the old data is kept alive
  and the offset within it is stored.
- Script bytes past the end of the resource read 0.
