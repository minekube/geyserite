//! Chunk data types for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk

mod bit_storage;
mod data_palette;
mod palette;
mod section;

pub use bit_storage::BitStorage;
pub use data_palette::DataPalette;
pub use palette::{GlobalPalette, ListPalette, MapPalette, Palette, PaletteType, SingletonPalette};
pub use section::ChunkSection;

// Re-export palette types for convenience
pub mod palettes {
    pub use super::palette::*;
}
