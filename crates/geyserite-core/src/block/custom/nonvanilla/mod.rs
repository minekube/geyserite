//! Non-vanilla custom block types
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla

pub mod java_block_state;
pub mod java_bounding_box;

pub use java_block_state::{JavaBlockState, JavaBlockStateBuilder, JavaBlockStateImpl};
pub use java_bounding_box::JavaBoundingBox;
