//! Moving piston block (prevents placement on Bedrock)
//!
//! Ported from: org/geysermc/geyser/level/block/type/MovingPistonBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/MovingPistonBlock.java

use crate::level::block::r#type::{Block, BlockState};
use crate::session::GeyserSession;
use bedrockrs_proto_core::types::Vec3;

/// Moving piston block - prevents placement to avoid flicker
pub struct MovingPistonBlock {
    base: Block,
}

impl MovingPistonBlock {
    /// Creates a new moving piston block
    pub fn new(java_identifier: String, builder: Block::Builder) -> Self {
        Self {
            base: Block::new(java_identifier, builder),
        }
    }

    /// Prevents moving_piston from being placed
    ///
    /// It's used for extending piston heads, but it isn't needed on Bedrock and causes pistons to flicker
    pub fn send_block_update_packet(
        &self,
        _session: &GeyserSession,
        _state: &BlockState,
        _definition: &bedrockrs_proto_core::types::block::BlockDefinition,
        _position: Vec3<i32>,
    ) {
        // Intentionally empty - prevents packet from being sent
    }
}
