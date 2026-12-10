// Scumm fields read or written by costume.rs

// own
pub costume_renderer: CostumeRenderer, // = CostumeRenderer::new()   (_costumeRenderer, ClassicCostumeRenderer)
pub costume_loader: CostumeLoader, // = CostumeLoader::new()   (_costumeLoader, ClassicCostumeLoader)

// other modules'
pub actors: Vec<Actor>, // actor.rs; _numActors (25) entries
pub virtscr: Vec<VirtScreen>, // gfx.rs; 4 entries (a [VirtScreen; 4] works as well: only indexed)
pub gdi: Gdi, // = Gdi::new()   gfx.rs; only gdi.mask_buffer is read, in cr_mask_read()
pub room_resource: i32, // = 0   (_roomResource)
pub num_actors: u8, // = 25   (_numActors)
