//! Non-vanilla custom block types
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla

pub mod java_bounding_box;
pub mod java_block_state;
pub mod non_vanilla_custom_block_data;

pub use java_bounding_box::*;
pub use java_block_state::*;
pub use non_vanilla_custom_block_data::*;
