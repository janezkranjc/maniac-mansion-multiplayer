//! Sound: the port of `sound.cpp` (class `Sound`, as SCUMM v2 uses it) and of
//! `players/player_v2base.cpp` + `players/player_v2.cpp` (class `Player_V2`
//! constructed with `pcjr == true`).
//!
//! `Sound` state lives in `self.sound`, its methods are `Scumm::snd_*`.
//! `Player_V2` state lives in `self.music`, its methods are `Scumm::music_*`.
//! The player itself touches nothing but its own state (the one exception is
//! `startSound`, which fetches the resource), so the synthesizer is written
//! as methods of `Music` and the `Scumm::music_*` functions are thin wrappers.

use crate::*;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// The rate `Player_V2` is created with: `_sampleRate(_mixer->getOutputRate())`,
/// and the mixer of the null backend is `MixerImpl(22050, true, ...)`
/// (`NullMixerManager::_outputRate = 22050`).
pub const MUSIC_SAMPLE_RATE: u32 = 22050;

/// `ConfMan.getInt("music_volume")`: the registered default; the host's
/// configuration file does not set it and nothing is muted.
/// `ScummEngine::syncSoundSettings()` hands it to the player at the end of
/// `ScummEngine::init()`.
pub const MUSIC_VOLUME: i32 = 192;

const DIGI_SND_MODE_EMPTY: u8 = 0x00;
const DIGI_SND_MODE_SFX: u8 = 0x01;
const DIGI_SND_MODE_TALKIE: u8 = 0x02;

/// `MidiDriverFlags`
const MDT_PCJR: i32 = 1 << 2;

/// `ScummEngine::getTimerFrequency()` for a DOS v2 game:
/// `PIT_BASE_FREQUENCY / PIT_V2_4_DIVISOR`.
const TIMER_FREQUENCY: f64 = 1193182.0 / 5041.0;

const FREQ_HZ: u32 = 236;
const FIXP_SHIFT: u32 = 16;
const PCJR_DECAY: u32 = 0xa000;
const NG_PRESET: u32 = 0x0f35;
const FB_WNOISE: i32 = 0x12000;
const FB_PNOISE: i32 = 0x08000;

/// `sizeof(ChannelInfo)` (a packed struct of 25 `uint16`).
const SIZEOF_CHANNEL_INFO: u16 = 50;
/// `sizeof(channel_data) / 2`
const CHANNEL_WORDS: usize = 25;

// ---------------------------------------------------------------------------
// Sound
// ---------------------------------------------------------------------------

/// One entry of `Sound::_soundQueue`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SoundQueueEntry {
    pub sound: i16,
    pub offset: i32,
    pub channel: i16,
    pub flags: i16,
    pub freq: i16,
    pub pan: i16,
    pub vol: i16,
}

/// The state of `Sound` (and the little of `SoundCD` and of the mixer that
/// the v2 paths can observe).
#[derive(Clone, Debug)]
pub struct Sound {
    pub midi_queue_pos: i16,
    pub midi_queue: [i16; 0x100],
    pub sound_queue_pos: i16,
    pub sound_queue: [SoundQueueEntry; 10],

    pub queued_sfx_offset: u32,
    pub queued_talkie_offset: u32,
    pub queued_sfx_len: u32,
    pub queued_talkie_len: u32,
    pub queued_sound_mode: u8,
    pub queued_sfx_channel: u8,
    pub mouth_sync_mode: bool,
    pub end_of_mouth_sync: bool,
    pub mouth_sync_times: [u16; 64],
    pub cur_sound_pos: u32,

    pub current_music: i16,

    pub sounds_paused: bool,
    pub digi_snd_mode: u8,
    pub last_sound: u32,
    pub speech_timer_mod: u32,

    pub music_type: i32,

    /// `_soundCD->_currentCDSound`. Nothing sets it in this game; it is here
    /// because sound 0 compares equal to it in `isSoundRunning`.
    pub current_cd_sound: i16,
    /// `_soundCD->_soundsPaused`
    pub cd_sounds_paused: bool,

    /// `_mixer->pauseAll(x)` was last called with this value. Only
    /// `music_mixer_callback` looks at it.
    pub mixer_paused: bool,
    /// The mixer channel the player registered itself on
    /// (`playStream(..., this, -1, ...)`, permanent, sound id -1) still
    /// exists. `_mixer->isSoundIDActive(-1)` is true as long as it does and
    /// `_mixer->stopID(-1)` removes it.
    pub mixer_player_channel: bool,
}

impl Default for Sound {
    fn default() -> Sound {
        Sound::new()
    }
}

impl Sound {
    /// `Sound::Sound`, followed by what `ScummEngine::setupMusic()` stores in
    /// `_musicType`.
    pub fn new() -> Sound {
        Sound {
            midi_queue_pos: 0,
            midi_queue: [0; 0x100],
            sound_queue_pos: 0,
            sound_queue: [SoundQueueEntry::default(); 10],
            queued_sfx_offset: 0,
            queued_talkie_offset: 0,
            queued_sfx_len: 0,
            queued_talkie_len: 0,
            queued_sound_mode: DIGI_SND_MODE_EMPTY,
            queued_sfx_channel: 0,
            mouth_sync_mode: false,
            end_of_mouth_sync: false,
            mouth_sync_times: [0; 64],
            cur_sound_pos: 0,
            current_music: 0,
            sounds_paused: false,
            digi_snd_mode: DIGI_SND_MODE_EMPTY,
            last_sound: 0,
            speech_timer_mod: 0,
            music_type: MDT_PCJR,
            current_cd_sound: 0,
            cd_sounds_paused: false,
            mixer_paused: false,
            mixer_player_channel: true,
        }
    }
}

impl Scumm {
    /// `Sound::startSound(sound)`. (The other parameters are for HE games and
    /// always default to 0 here; see `snd_start_sound_ex`.)
    pub fn snd_start_sound(&mut self, sound: i32) {
        self.snd_start_sound_ex(sound, 0, 0, 0, 0, 0, 0);
    }

    /// `Sound::startSound` with all its parameters.
    #[allow(clippy::too_many_arguments)]
    pub fn snd_start_sound_ex(&mut self, sound: i32, offset: i32, channel: i32, flags: i32, freq: i32, pan: i32, volume: i32) {
        if self.var_last_sound != 0xFF {
            self.scumm_vars[self.var_last_sound as usize] = sound;
        }
        self.sound.last_sound = sound as u32;

        self.snd_add_sound_to_queue_ex(sound, offset, channel, flags, freq, pan, volume);
    }

    /// `Sound::addSoundToQueue(sound)`
    pub fn snd_add_sound_to_queue(&mut self, sound: i32) {
        self.snd_add_sound_to_queue_ex(sound, 0, 0, 0, 0, 0, 0);
    }

    /// `Sound::addSoundToQueue` with all its parameters.
    #[allow(clippy::too_many_arguments)]
    pub fn snd_add_sound_to_queue_ex(&mut self, sound: i32, offset: i32, channel: i32, flags: i32, freq: i32, pan: i32, volume: i32) {
        self.mp_on_sound_queued(sound);
        assert!((self.sound.sound_queue_pos as usize) < self.sound.sound_queue.len());
        let e = &mut self.sound.sound_queue[self.sound.sound_queue_pos as usize];
        e.sound = sound as i16;
        e.offset = offset;
        e.channel = channel as i16;
        e.flags = flags as i16;
        e.freq = freq as i16;
        e.pan = pan as i16;
        e.vol = volume as i16;
        self.sound.sound_queue_pos += 1;
    }

    /// `Sound::processSound`
    pub fn snd_process_sound(&mut self) {
        self.snd_process_sfx_queues();
        self.snd_process_sound_queues();
    }

    /// `Sound::processSoundQueues`
    pub fn snd_process_sound_queues(&mut self) {
        let mut i: i32 = 0;

        while self.sound.sound_queue_pos != 0 {
            self.sound.sound_queue_pos -= 1;
            let snd = self.sound.sound_queue[self.sound.sound_queue_pos as usize].sound as i32;
            if snd != 0 {
                self.snd_trigger_sound(snd);
            }
        }

        // There is neither a Towns player nor iMUSE to hand the commands to:
        // the queue is only walked and emptied.
        while i < self.sound.midi_queue_pos as i32 {
            let num = self.sound.midi_queue[i as usize] as i32;
            i += 1;
            if i + num > self.sound.midi_queue_pos as i32 {
                panic!("processSoundQues: invalid num value");
            }
            if num > 0 {
                i += num;
            }
        }
        self.sound.midi_queue_pos = 0;
    }

    /// `Sound::triggerSound`
    pub fn snd_trigger_sound(&mut self, sound_id: i32) {
        // _soundCD->triggerCDSound(): no replacement audio tracks, not Loom.

        let ptr = match self.get_resource_address(RT_SOUND, sound_id) {
            Some(p) => p,
            None => return,
        };

        // The 'SBL ' (sampled effects of Monkey Island) and 'SOUN' (CD track)
        // branches: a v2 sound resource starts with its little endian size
        // followed by a zero word and never carries one of these tags (the
        // game's sounds were checked), so they are left out.
        let _ = ptr;

        self.mp_on_sound_start(sound_id);
        self.music_start_sound(sound_id);
    }

    /// `Sound::processSfxQueues`
    pub fn snd_process_sfx_queues(&mut self) {
        if self.sound.queued_sound_mode != DIGI_SND_MODE_EMPTY {
            if self.sound.queued_sound_mode & DIGI_SND_MODE_SFX != 0 {
                self.snd_start_talk_sound(self.sound.queued_sfx_offset, self.sound.queued_sfx_len, 1);
            }
            if self.sound.queued_sound_mode & DIGI_SND_MODE_TALKIE != 0 {
                self.snd_start_talk_sound(self.sound.queued_talkie_offset, self.sound.queued_talkie_len, 2);
            }
            self.sound.queued_sound_mode = DIGI_SND_MODE_EMPTY;
        }

        // `if ((_digiSndMode & DIGI_SND_MODE_TALKIE) && act != 0) { ... }`:
        // _digiSndMode only ever gains a bit inside startTalkSound(), which
        // returns before doing so when there is no speech file (see
        // snd_start_talk_sound), so the mouth sync / stopTalk() block cannot
        // run and is left out.

        if self.sound.digi_snd_mode & DIGI_SND_MODE_SFX != 0 {
            // isSfxFinished(): the mixer has no channel of kSFXSoundType.
            self.sound.digi_snd_mode &= !DIGI_SND_MODE_SFX;
        }
    }

    /// `Sound::startTalkSound`. The game has no speech file (`_sfxFilename`
    /// is empty): the C++ warns "SFX file not found" and returns.
    pub fn snd_start_talk_sound(&mut self, _offset: u32, _length: u32, _mode: i32) {}

    /// `Sound::stopTalkSound`
    pub fn snd_stop_talk_sound(&mut self) {
        if self.sound.digi_snd_mode & DIGI_SND_MODE_TALKIE != 0 {
            // _mixer->stopHandle(*_talkChannelHandle): nothing plays on it.
            self.sound.digi_snd_mode &= !DIGI_SND_MODE_TALKIE;
        }
    }

    /// `Sound::isMouthSyncOff`
    pub fn snd_is_mouth_sync_off(&mut self, pos: u32) -> bool {
        let mut j: u32;
        let mut val = true;
        let mut ms = 0usize;
        let delay: u32 = 0;

        self.sound.end_of_mouth_sync = false;
        loop {
            val = !val;
            j = self.sound.mouth_sync_times.get(ms).copied().unwrap_or(0xFFFF) as u32;
            ms += 1;
            if j == 0xFFFF {
                self.sound.end_of_mouth_sync = true;
                break;
            }
            if !(pos.wrapping_add(delay) > j) {
                break;
            }
        }

        val
    }

    /// `Sound::isSoundRunning`
    pub fn snd_is_sound_running(&mut self, sound: i32) -> i32 {
        if sound == self.sound.current_cd_sound as i32 {
            return self.snd_poll_cd();
        }

        if self.snd_mixer_is_sound_id_active(sound) {
            return 1;
        }

        if self.snd_is_sound_in_queue(sound) {
            return 1;
        }

        if sound > self.num_sounds || !self.res_is_resource_loaded(RT_SOUND, sound) {
            return 0;
        }

        self.music_get_sound_status(sound)
    }

    /// `Sound::isSoundInUse`
    pub fn snd_is_sound_in_use(&mut self, sound: i32) -> bool {
        if sound == self.sound.current_cd_sound as i32 {
            return self.snd_poll_cd() != 0;
        }

        if self.snd_mixer_is_sound_id_active(sound) {
            return true;
        }

        if self.snd_is_sound_in_queue(sound) {
            return true;
        }

        if !self.res_is_resource_loaded(RT_SOUND, sound) {
            return false;
        }

        self.music_get_sound_status(sound) != 0
    }

    /// `Sound::isSoundInQueue`
    pub fn snd_is_sound_in_queue(&mut self, sound: i32) -> bool {
        let mut i = self.sound.sound_queue_pos as i32;
        while i > 0 {
            i -= 1;
            if self.sound.sound_queue[i as usize].sound as i32 == sound {
                return true;
            }
        }

        let q = &self.sound.midi_queue;
        let at = |k: i32| -> i32 { q.get(k as usize).copied().unwrap_or(0) as i32 };
        let mut i: i32 = 0;
        while i < self.sound.midi_queue_pos as i32 {
            let num = at(i);
            i += 1;

            if num > 0 {
                if at(i) == 0x10F && at(i + 1) == 8 && at(i + 2) == sound {
                    return true;
                }
                i += num;
            }
        }
        false
    }

    /// `Sound::stopSound`
    pub fn snd_stop_sound(&mut self, sound: i32) {
        // _soundCD->stopCDSound(sound): `sound != 0 && sound == _currentCDSound`
        // is never true, _currentCDSound stays 0.

        // _mixer->stopID(sound)
        if sound == -1 {
            self.sound.mixer_player_channel = false;
        }

        self.music_stop_sound(sound);

        for e in self.sound.sound_queue.iter_mut() {
            if e.sound as i32 == sound {
                *e = SoundQueueEntry::default();
            }
        }
    }

    /// `Sound::stopAllSounds`
    pub fn snd_stop_all_sounds(&mut self) {
        // _soundCD->stopAllCDSounds(): _currentCDSound is 0.

        // Clear the (secondary) sound queue
        self.sound.last_sound = 0;
        self.sound.sound_queue_pos = 0;
        self.sound.sound_queue = [SoundQueueEntry::default(); 10];

        self.music_stop_all_sounds();

        // _mixer->stopAll(): the player's channel is permanent and stays.
    }

    /// `Sound::soundKludge`
    pub fn snd_sound_kludge(&mut self, list: &[i32], num: i32) {
        if list[0] == -1 {
            self.snd_process_sound();
        } else {
            self.sound.midi_queue[self.sound.midi_queue_pos as usize] = num as i16;
            self.sound.midi_queue_pos += 1;

            for i in 0..num {
                self.sound.midi_queue[self.sound.midi_queue_pos as usize] = list[i as usize] as i16;
                self.sound.midi_queue_pos += 1;
            }
        }
    }

    /// `Sound::talkSound`
    pub fn snd_talk_sound(&mut self, offset: u32, length: u32, mode: i32, channel: i32) {
        if mode == DIGI_SND_MODE_SFX as i32 {
            self.sound.queued_sfx_offset = offset;
            self.sound.queued_sfx_len = length;
            self.sound.queued_sfx_channel = channel as u8;
        } else {
            self.sound.queued_talkie_offset = offset;
            self.sound.queued_talkie_len = length;
        }

        self.sound.queued_sound_mode |= mode as u8;
    }

    /// `Sound::setupSound`: looks for a speech file; there is none.
    pub fn snd_setup_sound(&mut self) {}

    /// `Sound::pauseSounds`
    pub fn snd_pause_sounds(&mut self, pause: bool) {
        self.sound.sounds_paused = pause;
        self.sound.cd_sounds_paused = pause;

        // _mixer->pauseAll(pause)
        self.sound.mixer_paused = pause;

        // _soundCD->pauseCDSounds(pause): only for GF_AUDIOTRACKS.
    }

    /// `Sound::isSfxFileCompressed`
    pub fn snd_is_sfx_file_compressed(&mut self) -> bool {
        false
    }

    /// `Sound::hasSfxFile`
    pub fn snd_has_sfx_file(&mut self) -> bool {
        false
    }

    /// `Sound::isAudioDisabled`
    pub fn snd_is_audio_disabled(&mut self) -> bool {
        false
    }

    /// `Sound::speechIsPlaying`
    pub fn snd_speech_is_playing(&mut self) -> bool {
        false
    }

    /// `Sound::updateMusicTimer`
    pub fn snd_update_music_timer(&mut self) {
        if self.var_music_timer != 0xFF {
            // The music engine generates the timer data for us.
            let t = self.music_get_music_timer();
            self.scumm_vars[self.var_music_timer as usize] = (t as f64 * TIMER_FREQUENCY / 240.0) as i32;
        }
    }

    /// `Sound::pollCD`: `DefaultAudioCDManager::isPlaying()`, nothing ever plays.
    pub fn snd_poll_cd(&mut self) -> i32 {
        0
    }

    /// `Sound::updateCD`
    pub fn snd_update_cd(&mut self) {}

    /// `Sound::stopCD`
    pub fn snd_stop_cd(&mut self) {}

    /// `Sound::getCurrentCDSound`
    pub fn snd_get_current_cd_sound(&mut self) -> i32 {
        self.sound.current_cd_sound as i32
    }

    /// `_mixer->isSoundIDActive(id)`: the only channel there ever is on the
    /// mixer is the player's own stream, which was registered with id -1.
    fn snd_mixer_is_sound_id_active(&mut self, id: i32) -> bool {
        id == -1 && self.sound.mixer_player_channel
    }
}

// ---------------------------------------------------------------------------
// Player_V2 (PCjr)
// ---------------------------------------------------------------------------

/// `channel_data`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelData {
    pub time_left: u16,          // 00
    pub next_cmd: u16,           // 02
    pub base_freq: u16,          // 04
    pub freq_delta: u16,         // 06
    pub freq: u16,               // 08
    pub volume: u16,             // 10
    pub volume_delta: u16,       // 12
    pub tempo: u16,              // 14
    pub inter_note_pause: u16,   // 16
    pub transpose: u16,          // 18
    pub note_length: u16,        // 20
    pub hull_curve: u16,         // 22
    pub hull_offset: u16,        // 24
    pub hull_counter: u16,       // 26
    pub freqmod_table: u16,      // 28
    pub freqmod_offset: u16,     // 30
    pub freqmod_incr: u16,       // 32
    pub freqmod_multiplier: u16, // 34
    pub freqmod_modulo: u16,     // 36
    pub unknown: [u16; 4],       // 38 - 44
    pub music_timer: u16,        // 46
    pub music_script_nr: u16,    // 48
}

/// `Player_V2Base::ChannelInfo`: a union of `channel_data d` and
/// `uint16 array[25]`. `array[i]` is `array_get(i)` / `array_set(i, v)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelInfo {
    pub d: ChannelData,
}

impl ChannelInfo {
    /// `array[i]` for `i < 25`.
    pub fn array_get(&self, i: usize) -> u16 {
        let d = &self.d;
        match i {
            0 => d.time_left,
            1 => d.next_cmd,
            2 => d.base_freq,
            3 => d.freq_delta,
            4 => d.freq,
            5 => d.volume,
            6 => d.volume_delta,
            7 => d.tempo,
            8 => d.inter_note_pause,
            9 => d.transpose,
            10 => d.note_length,
            11 => d.hull_curve,
            12 => d.hull_offset,
            13 => d.hull_counter,
            14 => d.freqmod_table,
            15 => d.freqmod_offset,
            16 => d.freqmod_incr,
            17 => d.freqmod_multiplier,
            18 => d.freqmod_modulo,
            19..=22 => d.unknown[i - 19],
            23 => d.music_timer,
            24 => d.music_script_nr,
            _ => panic!("ChannelInfo::array_get({})", i),
        }
    }

    /// `array[i] = v` for `i < 25`.
    pub fn array_set(&mut self, i: usize, v: u16) {
        let d = &mut self.d;
        match i {
            0 => d.time_left = v,
            1 => d.next_cmd = v,
            2 => d.base_freq = v,
            3 => d.freq_delta = v,
            4 => d.freq = v,
            5 => d.volume = v,
            6 => d.volume_delta = v,
            7 => d.tempo = v,
            8 => d.inter_note_pause = v,
            9 => d.transpose = v,
            10 => d.note_length = v,
            11 => d.hull_curve = v,
            12 => d.hull_offset = v,
            13 => d.hull_counter = v,
            14 => d.freqmod_table = v,
            15 => d.freqmod_offset = v,
            16 => d.freqmod_incr = v,
            17 => d.freqmod_multiplier = v,
            18 => d.freqmod_modulo = v,
            19..=22 => d.unknown[i - 19] = v,
            23 => d.music_timer = v,
            24 => d.music_script_nr = v,
            _ => panic!("ChannelInfo::array_set({})", i),
        }
    }
}

/// The state of `Player_V2` (with `Player_V2Base`), PCjr mode.
#[derive(Clone, Debug)]
pub struct Music {
    // Player_V2Base
    pub is_v3_game: bool,
    pub pcjr: bool,
    pub header_len: i32,

    pub current_nr: i32,
    pub current_data: Option<ResData>,
    pub next_nr: i32,
    pub next_data: Option<ResData>,
    /// `byte *_retaddr`: where the last "call subroutine" came from.
    pub retaddr: Option<Ptr>,

    pub channels: [ChannelInfo; 5],

    pub music_timer: i32,
    pub music_timer_ctr: i32,
    pub ticks_per_music_timer: i32,

    // Player_V2
    pub update_step: u32,
    pub decay: u32,
    pub level: i32,
    pub rng: u32,
    pub volumetable: [u32; 16],

    pub timer_count: [i32; 4],
    pub timer_output: i32,

    pub sample_rate: u32,

    pub next_tick: u32,
    pub tick_len: u32,
}

impl Default for Music {
    fn default() -> Music {
        Music::new()
    }
}

/// `*p++`
fn script_u8(p: &mut Ptr) -> u8 {
    let v = p.data.get(p.off).copied().unwrap_or(0);
    p.off = p.off.wrapping_add(1);
    v
}

/// `READ_LE_UINT16(p)`
fn script_le16(p: &Ptr) -> u16 {
    let lo = p.data.get(p.off).copied().unwrap_or(0) as u16;
    let hi = p.data.get(p.off.wrapping_add(1)).copied().unwrap_or(0) as u16;
    lo | (hi << 8)
}

/// `p += n` for a signed `n`
fn script_add(p: &mut Ptr, n: i32) {
    p.off = (p.off as isize).wrapping_add(n as isize) as usize;
}

fn data_u8(d: &Option<ResData>, i: usize) -> i32 {
    match d {
        Some(d) => d.get(i).copied().unwrap_or(0) as i32,
        None => 0,
    }
}

impl Music {
    /// `Player_V2::Player_V2(scumm, mixer, true)` for the 22050 Hz mixer,
    /// followed by the `setMusicVolume(192)` that
    /// `ScummEngine::syncSoundSettings()` does when `ScummEngine::init()`
    /// finishes (before any sample is generated).
    pub fn new() -> Music {
        let mut m = Music::new_player(MUSIC_SAMPLE_RATE);
        m.set_music_volume(MUSIC_VOLUME);
        m
    }

    /// The constructor alone: `Player_V2Base::Player_V2Base` and
    /// `Player_V2::Player_V2` with `pcjr == true` and the given mixer rate.
    pub fn new_player(sample_rate: u32) -> Music {
        let mut m = Music {
            is_v3_game: false,
            pcjr: true,
            header_len: 4, // GF_OLD_BUNDLE
            current_nr: 0,
            current_data: None,
            next_nr: 0,
            next_data: None,
            retaddr: None,
            channels: [ChannelInfo::default(); 5],
            music_timer: 0,
            music_timer_ctr: 0,
            ticks_per_music_timer: 65535,
            update_step: 0,
            decay: 0,
            level: 0,
            rng: NG_PRESET,
            volumetable: [0; 16],
            timer_count: [0; 4],
            timer_output: 0,
            sample_rate,
            next_tick: 0,
            tick_len: 0,
        };

        m.next_tick = 0;
        m.tick_len = (m.sample_rate << FIXP_SHIFT) / FREQ_HZ;

        m.decay = PCJR_DECAY;
        m.update_step = (m.sample_rate << FIXP_SHIFT) / (111860 * 2);

        // Adapt _decay to sample rate.  It must be squared when
        // sample rate doubles.
        let mut i = 0;
        while (m.sample_rate << i) < 30000 {
            m.decay = m.decay.wrapping_mul(m.decay) / 65536;
            i += 1;
        }

        m.set_music_volume(255);
        m
    }

    /// `Player_V2::setMusicVolume`
    pub fn set_music_volume(&mut self, vol: i32) {
        let mut vol = vol;
        if vol > 255 {
            vol = 255;
        }

        /* scale to int16, FIXME: find best value */
        let mut out: f64 = vol as f64 * 128.0 / 3.0;

        /* build volume table (2dB per step) */
        for i in 0..15 {
            /* limit volume to avoid clipping */
            if out > 65535.0 {
                self.volumetable[i] = 0xffff;
            } else {
                self.volumetable[i] = (out as i32) as u32;
            }

            out /= 1.258925412; /* = 10 ^ (2/20) = 2dB */
        }
        self.volumetable[15] = 0;
    }

    /// `Player_V2::stopAllSounds`
    pub fn stop_all_sounds(&mut self) {
        for i in 0..4 {
            self.clear_channel(i);
        }
        self.next_nr = 0;
        self.current_nr = 0;
        self.next_data = None;
        self.current_data = None;
    }

    /// `Player_V2::stopSound`
    pub fn stop_sound(&mut self, nr: i32) {
        if self.next_nr == nr {
            self.next_nr = 0;
            self.next_data = None;
        }
        if self.current_nr == nr {
            for i in 0..4 {
                self.clear_channel(i);
            }
            self.current_nr = 0;
            self.current_data = None;
            self.chain_next_sound();
        }
    }

    /// `Player_V2::startSound`, after `getResourceAddress(rtSound, nr)` gave `data`.
    pub fn start_sound(&mut self, nr: i32, data: ResData) {
        let hl = self.header_len as usize;
        let mut nr = nr;
        let mut data: Option<ResData> = Some(data);

        let cprio: i32 = if self.current_data.is_some() { data_u8(&self.current_data, hl) } else { 0 };
        let mut prio: i32 = data_u8(&data, hl);
        let nprio: i32 = if self.next_data.is_some() { data_u8(&self.next_data, hl) } else { 0 };

        let mut restartable: i32 = data_u8(&data, hl + 1);

        if self.current_nr == 0 || cprio <= prio {
            let tnr = self.current_nr;
            let tprio = cprio;
            let tdata = self.current_data.clone();

            self.chain_sound(nr, data);
            nr = tnr;
            prio = tprio;
            data = tdata;
            restartable = if data.is_some() { data_u8(&data, hl + 1) } else { 0 };
        }

        if self.current_nr == 0 {
            nr = 0;
            self.next_nr = 0;
            self.next_data = None;
        }

        if nr != self.current_nr && restartable != 0 && (self.next_nr == 0 || nprio <= prio) {
            self.next_nr = nr;
            self.next_data = data;
        }
    }

    /// `Player_V2::getSoundStatus`
    pub fn get_sound_status(&self, nr: i32) -> i32 {
        (self.current_nr == nr || self.next_nr == nr) as i32
    }

    /// `Player_V2Base::getMusicTimer`
    pub fn get_music_timer(&self) -> i32 {
        // not a v3 game
        self.channels[0].d.music_timer as i32
    }

    /// `Player_V2Base::chainSound`
    pub fn chain_sound(&mut self, nr: i32, data: Option<ResData>) {
        let offset = self.header_len as usize + 10;

        self.current_nr = nr;
        self.current_data = data;

        for i in 0..4 {
            self.clear_channel(i);

            self.channels[i].d.music_script_nr = nr as u16;
            if let Some(data) = &self.current_data {
                let next_cmd = read_le16(data, offset + 2 * i);
                self.channels[i].d.next_cmd = next_cmd;
                if next_cmd != 0 {
                    self.channels[i].d.time_left = 1;
                }
            }
        }
        self.music_timer = 0;
    }

    /// `Player_V2Base::chainNextSound`
    pub fn chain_next_sound(&mut self) {
        if self.next_nr != 0 {
            let nr = self.next_nr;
            let data = self.next_data.clone();
            self.chain_sound(nr, data);
            self.next_nr = 0;
            self.next_data = None;
        }
    }

    /// `Player_V2Base::clear_channel`
    pub fn clear_channel(&mut self, i: usize) {
        self.channels[i] = ChannelInfo::default();
    }

    /// `channel->array[idx]` where `channel == &_channels[ch]`. The C++
    /// index is not checked; one past the channel's 25 words lands in the
    /// channels behind it, which is mirrored. Past `_channels[4]` it would
    /// read other members of the player: that reads as 0 here.
    fn array_get(&self, ch: usize, idx: usize) -> u16 {
        let flat = ch * CHANNEL_WORDS + idx;
        if flat < 5 * CHANNEL_WORDS {
            self.channels[flat / CHANNEL_WORDS].array_get(flat % CHANNEL_WORDS)
        } else {
            0
        }
    }

    /// `channel->array[idx] = v`; see `array_get`. A write past
    /// `_channels[4]` is dropped.
    fn array_set(&mut self, ch: usize, idx: usize, v: u16) {
        let flat = ch * CHANNEL_WORDS + idx;
        if flat < 5 * CHANNEL_WORDS {
            self.channels[flat / CHANNEL_WORDS].array_set(flat % CHANNEL_WORDS, v);
        }
    }

    /// `Player_V2Base::execute_cmd(&_channels[channel])`
    pub fn execute_cmd(&mut self, channel: usize) {
        let current_channel = channel;
        let mut channel = channel;

        // `goto check_stopped` skips everything up to the last part.
        if self.channels[channel].d.next_cmd != 0 {
            let cur = self.current_data.clone().expect("Player_V2: channel runs without sound data");
            let mut script_ptr = Ptr::new(cur.clone(), self.channels[channel].d.next_cmd as usize);

            'outer: loop {
                let mut opcode: u8 = script_u8(&mut script_ptr);
                if opcode >= 0xf8 {
                    match opcode {
                        0xf8 => {
                            // set hull curve
                            let b = script_ptr.data.get(script_ptr.off).copied().unwrap_or(0);
                            self.channels[channel].d.hull_curve = HULL_OFFSETS.get((b / 2) as usize).copied().unwrap_or(0);
                            script_add(&mut script_ptr, 1);
                        }

                        0xf9 => {
                            // set freqmod curve
                            let b = script_ptr.data.get(script_ptr.off).copied().unwrap_or(0);
                            self.channels[channel].d.freqmod_table = FREQMOD_OFFSETS.get((b / 4) as usize).copied().unwrap_or(0);
                            self.channels[channel].d.freqmod_modulo = FREQMOD_LENGTHS.get((b / 4) as usize).copied().unwrap_or(0);
                            script_add(&mut script_ptr, 1);
                        }

                        0xfd | 0xfa => {
                            if opcode == 0xfd {
                                // clear other channel
                                let mut value: u16 = script_le16(&script_ptr) / SIZEOF_CHANNEL_INFO;
                                script_add(&mut script_ptr, 2);
                                // All OOB accesses are mapped to the unused
                                // fifth channel.
                                if value as usize >= self.channels.len() {
                                    value = 4;
                                }
                                channel = value as usize;
                                // fall through
                            }

                            // clear current channel
                            let d = &mut self.channels[channel].d;
                            d.next_cmd = 0;
                            d.base_freq = 0;
                            d.freq_delta = 0;
                            d.freq = 0;
                            d.volume = 0;
                            d.volume_delta = 0;
                            d.inter_note_pause = 0;
                            d.transpose = 0;
                            d.hull_curve = 0;
                            d.hull_offset = 0;
                            d.hull_counter = 0;
                            d.freqmod_table = 0;
                            d.freqmod_offset = 0;
                            d.freqmod_incr = 0;
                            d.freqmod_multiplier = 0;
                            d.freqmod_modulo = 0;
                        }

                        0xfb => {
                            // ret from subroutine
                            script_ptr = self.retaddr.clone().expect("Player_V2: ret from subroutine without a call");
                        }

                        0xfc => {
                            // call subroutine
                            let offset: i16 = script_le16(&script_ptr) as i16;
                            script_add(&mut script_ptr, 2);
                            self.retaddr = Some(script_ptr.clone());
                            script_ptr = Ptr::new(cur.clone(), 0);
                            script_add(&mut script_ptr, offset as i32);
                        }

                        0xfe => {
                            // loop music
                            opcode = script_u8(&mut script_ptr);
                            let offset: i16 = script_le16(&script_ptr) as i16;
                            script_add(&mut script_ptr, 2);
                            let idx = (opcode / 2) as usize;
                            let jump = if self.array_get(channel, idx) == 0 {
                                true
                            } else {
                                let v = self.array_get(channel, idx).wrapping_sub(1);
                                self.array_set(channel, idx, v);
                                v != 0
                            };
                            if jump {
                                script_add(&mut script_ptr, offset as i32);
                            }
                        }

                        0xff => {
                            // set parameter
                            opcode = script_u8(&mut script_ptr);
                            let value: u16 = script_le16(&script_ptr);
                            self.array_set(channel, (opcode / 2) as usize, value);
                            script_add(&mut script_ptr, 2);
                            if opcode == 14 {
                                /* tempo var */
                                self.ticks_per_music_timer = 125;
                            }
                            if opcode == 0 {
                                break 'outer;
                            }
                        }

                        _ => {}
                    }
                } else {
                    // opcode < 0xf8
                    loop {
                        let mut note: i16;
                        let is_last_note: i32;
                        let dest_channel = ((opcode >> 5) & 3) as usize;

                        if opcode & 0x80 == 0 {
                            let mut tempo: i32 = self.channels[channel].d.tempo as i32;
                            if tempo == 0 {
                                tempo = 1;
                            }
                            // (An index past the 21 entries of the table reads
                            // whatever follows it in the C++; 0 here.)
                            let nl = NOTE_LENGTHS.get((opcode & 0x1f) as usize).copied().unwrap_or(0) as i32;
                            self.channels[channel].d.time_left = tempo.wrapping_mul(nl) as u16;

                            note = script_u8(&mut script_ptr) as i16;
                            is_last_note = (note & 0x80) as i32;
                            note &= 0x7f;
                            if note == 0x7f {
                                break 'outer;
                            }
                        } else {
                            let lo = script_u8(&mut script_ptr) as u16;
                            self.channels[channel].d.time_left = (((opcode & 7) as u16) << 8) | lo;

                            if opcode & 0x10 != 0 {
                                break 'outer;
                            }

                            is_last_note = 0;
                            note = (script_u8(&mut script_ptr) & 0x7f) as i16;
                        }

                        let myfreq: u16;
                        let time_left = self.channels[channel].d.time_left;
                        self.channels[dest_channel].d.time_left = time_left;
                        self.channels[dest_channel].d.note_length =
                            time_left.wrapping_sub(self.channels[dest_channel].d.inter_note_pause);
                        note = (note as i32 + self.channels[dest_channel].d.transpose as i32) as i16;
                        while note < 0 {
                            note += 12;
                        }
                        let octave: i16 = note / 12;
                        note %= 12;
                        self.channels[dest_channel].d.hull_offset = 0;
                        self.channels[dest_channel].d.hull_counter = 1;
                        if self.pcjr && dest_channel == 3 {
                            self.channels[dest_channel].d.hull_curve = (196 + note as i32 * 12) as u16;
                            myfreq = (384 - 64 * octave as i32) as u16;
                        } else {
                            // (A shift by 32 or more is undefined in the C++;
                            // it would take a transpose of several thousand.)
                            myfreq = (PCJR_FREQ_TABLE[note as usize] as i32).wrapping_shr(octave as u32) as u16;
                        }
                        self.channels[dest_channel].d.freq = myfreq;
                        self.channels[dest_channel].d.base_freq = myfreq;
                        if is_last_note != 0 {
                            break 'outer;
                        }
                        opcode = script_u8(&mut script_ptr);
                    }
                }
            }

            // end:
            channel = current_channel;
            if self.channels[channel].d.time_left != 0 {
                // script_ptr - _current_data
                self.channels[channel].d.next_cmd = script_ptr.off as u16;
                return;
            }

            self.channels[channel].d.next_cmd = 0;
        }

        // check_stopped:
        for i in 0..4 {
            if self.channels[i].d.time_left != 0 {
                return;
            }
        }

        self.current_nr = 0;
        self.current_data = None;
        self.chain_next_sound();
    }

    /// `Player_V2Base::next_freqs(&_channels[channel])`
    pub fn next_freqs(&mut self, channel: usize) {
        {
            let d = &mut self.channels[channel].d;
            d.volume = d.volume.wrapping_add(d.volume_delta);
            d.base_freq = d.base_freq.wrapping_add(d.freq_delta);

            if d.freqmod_modulo > 0 {
                d.freqmod_offset = ((d.freqmod_offset as i32 + d.freqmod_incr as i32) % d.freqmod_modulo as i32) as u16;
            } else {
                d.freqmod_offset = 0;
            }

            let fm = FREQMOD_TABLE
                .get(d.freqmod_table as usize + (d.freqmod_offset >> 4) as usize)
                .copied()
                .unwrap_or(0) as i32;
            d.freq = (fm * d.freqmod_multiplier as i32 / 256 + d.base_freq as i32) as u16;

            if d.note_length != 0 {
                d.note_length -= 1;
                if d.note_length == 0 {
                    d.hull_offset = 16;
                    d.hull_counter = 1;
                }
            }

            d.time_left = d.time_left.wrapping_sub(1);
        }
        if self.channels[channel].d.time_left == 0 {
            self.execute_cmd(channel);
        }

        let d = &mut self.channels[channel].d;
        if d.hull_counter != 0 {
            d.hull_counter -= 1;
            if d.hull_counter == 0 {
                loop {
                    let hull_ptr = d.hull_curve as usize + (d.hull_offset / 2) as usize;
                    let h0: i16 = HULLS.get(hull_ptr).copied().unwrap_or(0);
                    let h1: i16 = HULLS.get(hull_ptr + 1).copied().unwrap_or(0);
                    if h1 == -1 {
                        d.volume = h0 as u16;
                        if h0 == 0 {
                            d.volume_delta = 0;
                        }
                        d.hull_offset = d.hull_offset.wrapping_add(4);
                    } else {
                        d.volume_delta = h0 as u16;
                        d.hull_counter = h1 as u16;
                        d.hull_offset = d.hull_offset.wrapping_add(4);
                        break;
                    }
                }
            }
        }
    }

    /// `Player_V2Base::nextTick`
    pub fn next_tick(&mut self) {
        for i in 0..4 {
            if self.channels[i].d.time_left == 0 {
                continue;
            }
            self.next_freqs(i);
        }
        let ctr = self.music_timer_ctr;
        self.music_timer_ctr = self.music_timer_ctr.wrapping_add(1);
        if ctr >= self.ticks_per_music_timer {
            self.music_timer_ctr = 0;
            self.music_timer += 1;
        }
    }

    /// `Player_V2::readBuffer(data, numSamples)` with `numSamples == data.len()`.
    /// The stream is stereo: `data` is `numSamples / 2` frames of two equal
    /// samples each.
    pub fn read_buffer(&mut self, data: &mut [i16]) -> usize {
        let num_samples = data.len();

        let mut step: u32;
        let mut len: u32 = (num_samples as i32 / 2) as u32;
        let mut pos: usize = 0;

        loop {
            if (self.next_tick >> FIXP_SHIFT) == 0 {
                self.next_tick = self.next_tick.wrapping_add(self.tick_len);
                self.next_tick();
            }

            step = len;
            if step > (self.next_tick >> FIXP_SHIFT) {
                step = self.next_tick >> FIXP_SHIFT;
            }
            self.generate_pcjr_samples(&mut data[pos..pos + 2 * step as usize], step);
            pos += 2 * step as usize;
            self.next_tick = self.next_tick.wrapping_sub(step << FIXP_SHIFT);

            len -= step;
            if len == 0 {
                break;
            }
        }

        num_samples
    }

    /// `Player_V2::lowPassFilter`
    pub fn low_pass_filter(&mut self, sample: &mut [i16], len: u32) {
        for i in 0..len as usize {
            let s = sample[2 * i] as i32;
            self.level = ((self.level as u32)
                .wrapping_mul(self.decay)
                .wrapping_add((s as u32).wrapping_mul(0x10000u32.wrapping_sub(self.decay))) as i32)
                >> 16;
            sample[2 * i] = self.level as i16;
            sample[2 * i + 1] = self.level as i16;
        }
    }

    /// `Player_V2::squareGenerator`
    pub fn square_generator(&mut self, channel: usize, freq: i32, vol: i32, noise_feedback: i32, sample: &mut [i16], len: u32) {
        let mut period: i32 = self.update_step.wrapping_mul(freq as u32) as i32;
        let mut nsample: i32;
        if period == 0 {
            period = self.update_step as i32;
        }
        let bit: i32 = 1 << channel;

        for i in 0..len as usize {
            let mut duration: u32 = 0;

            if self.timer_output & bit != 0 {
                duration = duration.wrapping_add(self.timer_count[channel] as u32);
            }

            self.timer_count[channel] = self.timer_count[channel].wrapping_sub(1 << FIXP_SHIFT);
            while self.timer_count[channel] <= 0 {
                if noise_feedback != 0 {
                    if self.rng & 1 != 0 {
                        self.rng ^= noise_feedback as u32;
                        self.timer_output ^= bit;
                    }
                    self.rng >>= 1;
                } else {
                    self.timer_output ^= bit;
                }

                if self.timer_output & bit != 0 {
                    duration = duration.wrapping_add(period as u32);
                }

                self.timer_count[channel] = self.timer_count[channel].wrapping_add(period);
            }

            if self.timer_output & bit != 0 {
                duration = duration.wrapping_sub(self.timer_count[channel] as u32);
            }

            nsample = (sample[2 * i] as i32).wrapping_add(
                (duration.wrapping_sub(1 << (FIXP_SHIFT - 1)) as i32).wrapping_mul(self.volumetable[vol as usize] as i32)
                    >> FIXP_SHIFT,
            );
            /* overflow: clip value */
            if nsample > 0x7fff {
                nsample = 0x7fff;
            }
            if nsample < -0x8000 {
                nsample = -0x8000;
            }
            sample[2 * i] = nsample as i16;
            // sample[2 * i + 1] is written by the low pass filter
        }
    }

    /// `Player_V2::generatePCjrSamples`
    pub fn generate_pcjr_samples(&mut self, data: &mut [i16], len: u32) {
        let mut freq: i32;
        let mut vol: i32;

        for s in data[..2 * len as usize].iter_mut() {
            *s = 0;
        }
        let mut hasdata = false;

        for i in 1..3usize {
            freq = (self.channels[i].d.freq >> 6) as i32;
            if self.channels[i].d.volume != 0 && self.channels[i].d.time_left != 0 {
                for j in 0..i {
                    if self.channels[j].d.volume != 0
                        && self.channels[j].d.time_left != 0
                        && freq == (self.channels[j].d.freq >> 6) as i32
                    {
                        /* HACK: this channel is playing at
                         * the same frequency as another.
                         * Synchronize it to the same phase to
                         * prevent interference.
                         */
                        self.timer_count[i] = self.timer_count[j];
                        self.timer_output ^=
                            (1 << i) & (self.timer_output ^ self.timer_output.wrapping_shl((i - j) as u32));
                    }
                }
            }
        }

        for i in 0..4usize {
            freq = (self.channels[i].d.freq >> 6) as i32;
            vol = (65535 - self.channels[i].d.volume as i32) >> 12;
            if self.channels[i].d.volume == 0 || self.channels[i].d.time_left == 0 {
                self.timer_count[i] = (self.timer_count[i] as u32).wrapping_sub(len << FIXP_SHIFT) as i32;
                if self.timer_count[i] < 0 {
                    self.timer_count[i] = 0;
                }
            } else if i < 3 {
                hasdata = true;
                self.square_generator(i, freq, vol, 0, data, len);
            } else {
                let noise_fb: i32 = if freq & 4 != 0 { FB_WNOISE } else { FB_PNOISE };
                let n: i32 = freq & 3;

                freq = if n == 3 { 2 * (self.channels[2].d.freq >> 6) as i32 } else { 1 << (5 + n) };
                hasdata = true;
                self.square_generator(i, freq, vol, noise_fb, data, len);
            }
        }

        if self.level != 0 || hasdata {
            self.low_pass_filter(data, len);
        }
    }
}

impl Scumm {
    /// `Player_V2::setMusicVolume`
    pub fn music_set_music_volume(&mut self, vol: i32) {
        self.music.set_music_volume(vol);
    }

    /// `Player_V2::startSound`
    pub fn music_start_sound(&mut self, nr: i32) {
        let data = self.get_resource_address(RT_SOUND, nr);
        assert!(data.is_some());
        self.music.start_sound(nr, data.unwrap());
    }

    /// `Player_V2::stopSound`
    pub fn music_stop_sound(&mut self, nr: i32) {
        self.music.stop_sound(nr);
    }

    /// `Player_V2::stopAllSounds`
    pub fn music_stop_all_sounds(&mut self) {
        self.music.stop_all_sounds();
    }

    /// `Player_V2::getSoundStatus`
    pub fn music_get_sound_status(&mut self, nr: i32) -> i32 {
        self.music.get_sound_status(nr)
    }

    /// `Player_V2Base::getMusicTimer`
    pub fn music_get_music_timer(&mut self) -> i32 {
        self.music.get_music_timer()
    }

    /// `Player_V2::getRate`
    pub fn music_get_rate(&mut self) -> i32 {
        self.music.sample_rate as i32
    }

    /// `Player_V2Base::nextTick`
    pub fn music_next_tick(&mut self) {
        self.music.next_tick();
    }

    /// `Player_V2Base::clear_channel`
    pub fn music_clear_channel(&mut self, i: i32) {
        self.music.clear_channel(i as usize);
    }

    /// `Player_V2Base::chainSound`
    pub fn music_chain_sound(&mut self, nr: i32, data: Option<ResData>) {
        self.music.chain_sound(nr, data);
    }

    /// `Player_V2Base::chainNextSound`
    pub fn music_chain_next_sound(&mut self) {
        self.music.chain_next_sound();
    }

    /// `Player_V2::readBuffer(buffer, numSamples)` with
    /// `numSamples == out.len()`; returns `numSamples`.
    ///
    /// The C++ stream is **stereo** (`isStereo()` is true): `out` receives
    /// `out.len() / 2` frames, left and right sample equal. The host
    /// (`MPHost::emitAudio`) asks for `frames * 2` samples and sends every
    /// even one as 16 bit mono at `MUSIC_SAMPLE_RATE`.
    pub fn music_read_buffer(&mut self, out: &mut [i16]) -> usize {
        self.music.read_buffer(out)
    }

    /// One `MixerImpl::mixCallback()` of the null backend, which
    /// `OSystem_NULL::pollEvent()` makes on every call: when the mixer is not
    /// paused the player is read for 512 frames, in the two pieces of 512
    /// samples the rate converter asks for, and the result is thrown away.
    /// This is what moves the synthesizer along before the host pauses the
    /// mixer at the end of its boot.
    pub fn music_mixer_callback(&mut self) {
        if self.sound.mixer_paused || !self.sound.mixer_player_channel {
            return;
        }
        let mut buf = [0i16; 512];
        self.music.read_buffer(&mut buf);
        self.music.read_buffer(&mut buf);
    }
}

// ---------------------------------------------------------------------------
// Tables of player_v2base.cpp (generated from the C++ source)
// ---------------------------------------------------------------------------

static NOTE_LENGTHS: [u8; 21] = [
    0, 0, 0, 2, 0, 3, 4, 5, 6, 8, 9, 12, 16, 18, 24, 32,
    36, 48, 64, 72, 96,
];

static HULL_OFFSETS: [u16; 15] = [
    0, 12, 24, 36, 48, 60, 72, 88, 104, 120, 136, 256, 152, 164, 180,
];

static HULLS: [i16; 340] = [
    3, -1, 0, 0, 0, 0, 0, 0, 0, -1, 0, 0,
    3, -1, 0, 32, 0, -1, 0, 0, 0, -1, 0, 0,
    3, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    3, -1, 0, 2, 0, -1, 0, 0, 0, -1, 0, 0,
    3, -1, 0, 6, 0, -1, 0, 0, 0, -1, 0, 0,
    3, -1, 0, 16, 0, -1, 0, 0, 0, -1, 0, 0,
    -5536, -1, -1000, 20, 0, 0, 0, 0, -25536, -1, -5000, 5,
    0, -1, 0, 0, -15536, -1, 0, 8, 30000, -1, 0, 0,
    28000, -1, -5000, 5, 0, -1, 0, 0, -5536, -1, -2000, 16,
    0, 0, 0, 0, 28000, -1, -6000, 5, 0, -1, 0, 0,
    -10536, -1, 0, 8, -30536, -1, 0, 0, -25536, -1, -2000, 10,
    0, -1, 0, 0, -5536, -1, 0, 4, -2000, 8, 0, 0,
    -25536, -1, -6000, 5, 0, -1, 0, 0, 0, -1, 150, 340,
    -150, 340, 0, -1, 0, -1, 0, 0, 20000, -1, 4000, 7,
    1000, 15, 0, 0, -30536, -1, -2000, 15, 0, -1, 0, 0,
    -30536, -1, 500, 20, 0, 0, 0, 0, -20536, -1, -500, 60,
    0, -1, 0, 0, -21536, -1, -4400, 10, 0, -1, 0, 0,
    0, -1, 0, 0, -12536, -1, -5300, 10, 0, -1, 0, 0,
    0, -1, 0, 0, -2536, -1, -6300, 10, 0, -1, 0, 0,
    0, -1, 0, 0, -21536, -1, -1375, 32, 0, -1, 0, 0,
    0, -1, 0, 0, -12536, -1, -1656, 32, 0, -1, 0, 0,
    0, -1, 0, 0, -2536, -1, -1968, 32, 0, -1, 0, 0,
    0, -1, 0, 0, -21536, -1, -733, 60, 0, -1, 0, 0,
    0, -1, 0, 0, -12536, -1, -883, 60, 0, -1, 0, 0,
    0, -1, 0, 0, -2536, -1, -1050, 60, 0, -1, 0, 0,
    0, -1, 0, 0, -21536, -1, -488, 90, 0, -1, 0, 0,
    0, -1, 0, 0, -12536, -1, -588, 90, 0, -1, 0, 0,
    0, -1, 0, 0, -2536, -1, -700, 90, 0, -1, 0, 0,
    0, -1, 0, 0,
];

static FREQMOD_LENGTHS: [u16; 5] = [
    4096, 4096, 32, 8192, 4096,
];

static FREQMOD_OFFSETS: [u16; 5] = [
    0, 256, 512, 770, 514,
];

static FREQMOD_TABLE: [i8; 1282] = [
    0, 3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45,
    48, 51, 54, 57, 59, 62, 65, 67, 70, 73, 75, 78, 80, 82, 85, 87,
    89, 91, 94, 96, 98, 100, 102, 103, 105, 107, 108, 110, 112, 113, 114, 116,
    117, 118, 119, 120, 121, 122, 123, 123, 124, 125, 125, 126, 126, 126, 126, 126,
    126, 126, 126, 126, 126, 126, 125, 125, 124, 123, 123, 122, 121, 120, 119, 118,
    117, 116, 114, 113, 112, 110, 108, 107, 105, 103, 102, 100, 98, 96, 94, 91,
    89, 87, 85, 82, 80, 78, 75, 73, 70, 67, 65, 62, 59, 57, 54, 51,
    48, 45, 42, 39, 36, 33, 30, 27, 24, 21, 18, 15, 12, 9, 6, 3,
    0, -3, -6, -9, -12, -15, -18, -21, -24, -27, -30, -33, -36, -39, -42, -45,
    -48, -51, -54, -57, -59, -62, -65, -67, -70, -73, -75, -78, -80, -82, -85, -87,
    -89, -91, -94, -96, -98, -100, -102, -103, -105, -107, -108, -110, -112, -113, -114, -116,
    -117, -118, -119, -120, -121, -122, -123, -123, -124, -125, -125, -126, -126, -126, -126, -126,
    -126, -126, -126, -126, -126, -126, -125, -125, -124, -123, -123, -122, -121, -120, -119, -118,
    -117, -116, -114, -113, -112, -110, -108, -107, -105, -103, -102, -100, -98, -96, -94, -91,
    -89, -87, -85, -82, -80, -78, -75, -73, -70, -67, -65, -62, -59, -57, -54, -51,
    -48, -45, -42, -39, -36, -33, -30, -27, -24, -21, -18, -15, -12, -9, -6, -3,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
    80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
    96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111,
    112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127,
    -128, -127, -126, -125, -124, -123, -122, -121, -120, -119, -118, -117, -116, -115, -114, -113,
    -112, -111, -110, -109, -108, -107, -106, -105, -104, -103, -102, -101, -100, -99, -98, -97,
    -96, -95, -94, -93, -92, -91, -90, -89, -88, -87, -86, -85, -84, -83, -82, -81,
    -80, -79, -78, -77, -76, -75, -74, -73, -72, -71, -70, -69, -68, -67, -66, -65,
    -64, -63, -62, -61, -60, -59, -58, -57, -56, -55, -54, -53, -52, -51, -50, -49,
    -48, -47, -46, -45, -44, -43, -42, -41, -40, -39, -38, -37, -36, -35, -34, -33,
    -32, -31, -30, -29, -28, -27, -26, -25, -24, -23, -22, -21, -20, -19, -18, -17,
    -16, -15, -14, -13, -12, -11, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1,
    -120, 120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120, -120,
    -120, -120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120,
    120, 120, 41, 35, -66, -124, -31, 108, -42, -82, 82, -112, 73, -15, -15, -69,
    -23, -21, -77, -90, -37, 60, -121, 12, 62, -103, 36, 94, 13, 28, 6, -73,
    71, -34, -77, 18, 77, -56, 67, -69, -117, -90, 31, 3, 90, 125, 9, 56,
    37, 31, 93, -44, -53, -4, -106, -11, 69, 59, 19, 13, -119, 10, 28, -37,
    -82, 50, 32, -102, 80, -18, 64, 120, 54, -3, 18, 73, 50, -10, -98, 125,
    73, -36, -83, 79, 20, -14, 68, 64, 102, -48, 107, -60, 48, -73, 50, 59,
    -95, 34, -10, 34, -111, -99, -31, -117, 31, -38, -80, -54, -103, 2, -71, 114,
    -99, 73, 44, -128, 126, -59, -103, -43, -23, -128, -78, -22, -55, -52, 83, -65,
    103, -42, -65, 20, -42, 126, 45, -36, -114, 102, -125, -17, 87, 73, 97, -1,
    105, -113, 97, -51, -47, 30, -99, -100, 22, 114, 114, -26, 29, -16, -124, 79,
    74, 119, 2, -41, -24, 57, 44, 83, -53, -55, 18, 30, 51, 116, -98, 12,
    -12, -43, -44, -97, -44, -92, 89, 126, 53, -49, 50, 34, -12, -52, -49, -45,
    -112, 45, 72, -45, -113, 117, -26, -39, 29, 42, -27, -64, -9, 43, 120, -127,
    -121, 68, 14, 95, 80, 0, -44, 97, -115, -66, 123, 5, 21, 7, 59, 51,
    -126, 31, 24, 112, -110, -38, 100, 84, -50, -79, -123, 62, 105, 21, -8, 70,
    106, 4, -106, 115, 14, -39, 22, 47, 103, 104, -44, -9, 74, 74, -48, 87,
    104, 118, -6, 22, -69, 17, -83, -82, 36, -120, 121, -2, 82, -37, 37, 67,
    -27, 60, -12, 69, -45, -40, 40, -50, 11, -11, -59, 96, 89, 61, -105, 39,
    -118, 89, 118, 45, -48, -62, -55, -51, 104, -44, 73, 106, 121, 37, 8, 97,
    64, 20, -79, 59, 106, -91, 17, 40, -63, -116, -42, -87, 11, -121, -105, -116,
    47, -15, 21, 29, -102, -107, -63, -101, -31, -64, 126, -23, -88, -102, -89, -122,
    -62, -75, 84, -65, -102, -25, -39, 35, -47, 85, -112, 56, 40, -47, -39, 108,
    -95, 102, 94, 78, -31, 48, -100, -2, -39, 113, -97, -30, -91, -30, 12, -101,
    -76, 71, 101, 56, 42, 70, -119, -87, -126, 121, 122, 118, 120, -62, 99, -79,
    38, -33, -38, 41, 109, 62, 98, -32, -106, 18, 52, -65, 57, -90, 63, -119,
    94, -15, 109, 14, -29, 108, 40, -95, 30, 32, 29, -53, -62, 3, 63, 65,
    7, -124, 15, 20, 5, 101, 27, 40, 97, -55, -59, -25, 44, -114, 70, 54,
    8, -36, -13, -88, -115, -2, -66, -14, -21, 113, -1, -96, -48, 59, 117, 6,
    -116, 126, -121, 120, 115, 77, -48, -66, -126, -66, -37, -62, 70, 65, 43, -116,
    -6, 48, 127, 112, -16, -89, 84, -122, 50, -107, -86, 91, 104, 19, 11, -26,
    -4, -11, -54, -66, 125, -97, -119, -118, 65, 27, -3, -72, 79, 104, -10, 114,
    123, 20, -103, -51, -45, 13, -16, 68, 58, -76, -90, 102, 83, 51, 11, -53,
    -95, 16,
];

static PCJR_FREQ_TABLE: [u16; 12] = [
    65472, 61760, 58304, 55040, 52032, 49024, 46272, 43648, 41216, 38912, 36736, 34624,
];
