//! Trapdoor block
//!
//! Ported from: org/geysermc/geyser/level/block/type/TrapDoorBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/TrapDoorBlock.java

use super::block::Block;

/// Trapdoor block
///
/// Ported from: org/geysermc/geyser/level/block/type/TrapDoorBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/TrapDoorBlock.java
pub struct TrapDoorBlock {
    block: Block,
}

impl TrapDoorBlock {
    pub fn new(java_identifier: String, java_id: i32) -> Self {
        Self {
            block: Block::new(java_identifier, java_id),
        }
    }

    pub fn block(&self) -> &Block {
        &self.block
    }
}
