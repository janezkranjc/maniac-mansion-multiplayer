//! Starting the engine and keeping time.

use crate::*;

impl Scumm {
    /// `Common::RandomSource::setSeed`
    pub fn rnd_set_seed(&mut self, seed: u32) {
        self.rnd_seed = if seed == 0 { 1 } else { seed };
    }

    fn rnd_scramble_seed(&mut self) {
        // Marsaglia's xorshift, as ScummVM has it.
        self.rnd_seed ^= self.rnd_seed >> 13;
        self.rnd_seed ^= self.rnd_seed << 21;
        self.rnd_seed ^= self.rnd_seed >> 11;
    }

    /// `Common::RandomSource::getRandomNumber`: a number in `0..=max`.
    pub fn rnd_get_random_number(&mut self, max: u32) -> u32 {
        self.rnd_scramble_seed();
        let v = self.rnd_seed.wrapping_mul(0xDEADBF03);
        if max == u32::MAX {
            v
        } else {
            v % (max + 1)
        }
    }

    pub fn rnd_get_random_number_rng(&mut self, min: u32, max: u32) -> u32 {
        self.rnd_get_random_number(max - min) + min
    }

    pub fn get_millis(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    /// The talk speed lives in the configuration in the C++; there is none here.
    pub fn set_talk_speed(&mut self, _talkspeed: i32) {}

    /// Wait until the given number of quarter jiffies has passed since the
    /// last wait ended.
    pub fn wait_for_timer(&mut self, quarter_frames: i32, _freeze_mac_gui: bool) {
        if self.fast_mode & 2 != 0 {
            self.last_wait_time = self.get_millis();
            return;
        }
        // One quarter jiffy: 1000 / (1193182 / 5041) ms.
        self.wait_fraction += quarter_frames as f64 * (1000.0 * 5041.0 / 1193182.0);
        let whole = self.wait_fraction.floor();
        self.wait_fraction -= whole;
        let mut delay = whole as u32;

        let cur = self.get_millis();
        let diff = cur.wrapping_sub(self.last_wait_time);
        delay = if delay > diff { delay - diff } else { 0 };
        let end_time = cur + delay;
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay as u64));
        }
        let cur = self.get_millis();
        self.last_wait_time = if cur > end_time + 50 { cur } else { end_time };
    }

    /// `ScummEngine::init` and the start of `ScummEngine::go`.
    pub fn start(&mut self) {
        if std::env::var_os("MANSION_MP_FAST").is_some() || (std::env::var_os("MANSION_MP_STEP").is_some() && std::env::var_os("MANSION_MP_DEBUG").is_some()) {
            self.fast_mode = 2;
        }
        // Seeded from the clock, as ScummVM does.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u32).unwrap_or(1);
        self.rnd_set_seed(now);

        // Several rooms are in use at once; never expire resources.
        self.res_set_heap_threshold(0x7FF_FFFF, 0x7FF_FFFF);
        self.text_surface.create(320, 200);
        self.setup_scumm_vars();
        self.read_index_file();
        self.reset_scumm();
        self.reset_scumm_vars();

        self.last_wait_time = self.get_millis();
        self.mp_init();
        self.run_bootscript();
        self.mp_boot();
    }

    /// One turn of the main loop of `ScummEngine::go`.
    pub fn frame(&mut self) {
        let mut delta = self.scumm_vars[self.var_timer_next as usize];
        if delta < 1 {
            delta = 1;
        }
        self.wait_for_timer(delta * 4, false);
        self.mp_tick(delta);
    }

    /// `ScummEngine::scummLoop`: one frame of the single player game. Only
    /// used while the world boots; after that the host runs the pieces.
    pub fn scumm_loop(&mut self, delta: i32) {
        let mut delta = delta;
        if delta > 15 {
            delta = 15;
        }

        self.decrease_script_delay(delta);

        self.talk_delay -= delta as i16;
        if self.talk_delay < 0 {
            self.talk_delay = 0;
        }

        // Record the current ego actor before any scripts (including input
        // scripts) get a chance to run.
        let mut old_ego = 0;
        if self.var_ego != 0xFF {
            old_ego = self.scumm_vars[self.var_ego as usize];
        }

        self.display_dialog();
        self.process_input();
        self.scumm_loop_update_scumm_vars();
        self.snd_update_music_timer();

        self.run_all_scripts();
        self.check_exec_verbs();
        self.check_and_run_sentence_script();

        if self.current_room == 0 {
            self.draw_dirty_screen_parts();
        } else {
            self.walk_actors();
            self.move_camera();
            self.update_object_states();
            self.scumm_loop_handle_drawing();
            self.scumm_loop_handle_actors();
            self.full_redraw = false;
            self.scumm_loop_handle_effects();
            let ego_changed = old_ego != self.scumm_vars[self.var_ego as usize];
            self.handle_mouse_over(ego_changed);
            self.update_palette();
            self.draw_dirty_screen_parts();
            self.play_actor_sounds();
        }

        self.scumm_loop_handle_sound();
        self.camera.last = self.camera.cur;
        self.res_increase_expire_counter();
        self.animate_cursor();
    }
}
