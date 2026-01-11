//! Water block
//!
//! Ported from: org/geysermc/geyser/level/block/type/WaterBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/WaterBlock.java

use super::block::Block;

/// Water block
///
/// Ported from: org/geysermc/geyser/level/block/type/WaterBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/WaterBlock.java
pub struct WaterBlock {
    block: Block,
}

impl WaterBlock {
    pub fn new(java_identifier: String, java_id: i32) -> Self {
        Self {
            block: Block::new(java_identifier, java_id),
        }
    }

    pub fn block(&self) -> &Block {
        &self.block
    }
}
