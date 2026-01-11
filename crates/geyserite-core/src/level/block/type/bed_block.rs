//! Bed block
//!
//! Ported from: org/geysermc/geyser/level/block/type/BedBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/BedBlock.java

use super::block::Block;

/// Bed block
///
/// Ported from: org/geysermc/geyser/level/block/type/BedBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/BedBlock.java
pub struct BedBlock {
    block: Block,
}

impl BedBlock {
    pub fn new(java_identifier: String, java_id: i32) -> Self {
        Self {
            block: Block::new(java_identifier, java_id),
        }
    }

    pub fn block(&self) -> &Block {
        &self.block
    }
}
