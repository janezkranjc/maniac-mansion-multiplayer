// Scumm fields that sound.rs reads or writes.
pub scumm_vars: Vec<i32>, // = vec![0; 800]   (_scummVars; written at VAR_LAST_SOUND and VAR_MUSIC_TIMER)
pub var_last_sound: u8, // = 0xFF, ScummEngine_v2::setupScummVars sets 37
pub var_music_timer: u8, // = 0xFF, ScummEngine_v2::setupScummVars sets 17
pub num_sounds: i32, // = 0, _numSounds, set by the index file reader
pub sound: Sound, // = Sound::new()
pub music: Music, // = Music::new()
