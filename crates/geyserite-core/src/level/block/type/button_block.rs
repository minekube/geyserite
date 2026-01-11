//! Button block
//!
//! Ported from: org/geysermc/geyser/level/block/type/ButtonBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ButtonBlock.java

use super::block::Block;

/// Button block
///
/// Ported from: org/geysermc/geyser/level/block/type/ButtonBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ButtonBlock.java
pub struct ButtonBlock {
    block: Block,
}

impl ButtonBlock {
    pub fn new(java_identifier: String, java_id: i32) -> Self {
        Self {
            block: Block::new(java_identifier, java_id),
        }
    }

    pub fn block(&self) -> &Block {
        &self.block
    }
}
