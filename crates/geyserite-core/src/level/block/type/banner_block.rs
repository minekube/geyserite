//! Banner block
//!
//! Ported from: org/geysermc/geyser/level/block/type/BannerBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/BannerBlock.java

use super::block::Block;

/// Banner block
///
/// Ported from: org/geysermc/geyser/level/block/type/BannerBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/BannerBlock.java
pub struct BannerBlock {
    block: Block,
}

impl BannerBlock {
    pub fn new(java_identifier: String, java_id: i32) -> Self {
        Self {
            block: Block::new(java_identifier, java_id),
        }
    }

    pub fn block(&self) -> &Block {
        &self.block
    }
}
