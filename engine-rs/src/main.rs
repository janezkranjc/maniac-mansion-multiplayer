//! Shared-world engine for Maniac Mansion (enhanced, DOS).
//!
//! A port of the parts of ScummVM's SCUMM engine the game needs, with the
//! multiplayer host built in. See PORTING.md.

mod actor;
mod core;
mod engine;
mod costume;
mod gfx;
mod mp;
mod prelude;
mod resource;
mod script;
mod sound;
mod text;
mod view;

pub use crate::actor::*;
pub use crate::core::*;
pub use crate::costume::*;
pub use crate::gfx::*;
pub use crate::mp::*;
pub use crate::prelude::*;
pub use crate::resource::*;
pub use crate::script::*;
pub use crate::sound::*;
pub use crate::text::*;
pub use crate::view::*;

fn main() {
    let game_dir = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: mansion-engine <directory with the game's files>");
        std::process::exit(2);
    });
    let mut vm = Scumm::new(game_dir);
    vm.start();
    loop {
        vm.frame();
    }
}
