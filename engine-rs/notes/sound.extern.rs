// Functions sound.rs calls but does not define.

// resource.rs
fn get_resource_address(&mut self, type_: i32, idx: i32) -> Option<ResData>; // getResourceAddress(rtSound, n)
fn res_is_resource_loaded(&mut self, type_: i32, idx: i32) -> bool; // _res->isResourceLoaded(rtSound, n)

// mp.rs
fn mp_on_sound_queued(&mut self, sound: i32); // MPHost::onSoundQueued, from Sound::addSoundToQueue
fn mp_on_sound_start(&mut self, sound: i32); // MPHost::onSoundStart, from Sound::triggerSound

// No fields of other modules' types are used. From the prelude: RT_SOUND, ResData, Ptr, read_le16.
