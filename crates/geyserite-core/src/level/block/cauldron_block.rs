//! Cauldron block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/CauldronBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/CauldronBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::session::GeyserSession;
use nbtx::NbtMap;

/// Cauldron block type
///
/// Implements block entity tag creation for proper cauldron rendering on chunk load.
/// As of 1.18.30, this is required to make rendering not look weird on chunk load
/// (lava and snow cauldrons look dim without the proper tag).
pub struct CauldronBlock {
    /// Base block data
    base: Block,
}

impl CauldronBlock {
    /// Creates a new cauldron block
    ///
    /// # Arguments
    /// * `java_identifier` - The Java identifier for this block
    /// * `builder` - The block builder with configuration
    pub fn new(java_identifier: String, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }

    /// Gets the base block data
    pub fn base(&self) -> &Block {
        &self.base
    }

    /// Creates the NBT tag for this cauldron block entity
    ///
    /// Required for proper rendering of lava and snow cauldrons on chunk load.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `position` - The position of the block (x, y, z)
    /// * `block_state` - The block state
    ///
    /// # Returns
    /// The NBT map for the cauldron block entity
    pub fn create_tag(
        &self,
        _session: &GeyserSession,
        position: (i32, i32, i32),
        _block_state: &BlockState,
    ) -> NbtMap {
        // As of 1.18.30: this is required to make rendering not look weird on chunk load
        // (lava and snow cauldrons look dim without the proper tag)
        NbtMap::builder()
            .put_int("x", position.0)
            .put_int("y", position.1)
            .put_int("z", position.2)
            .put_string("id", "Cauldron")
            .put_byte("isMovable", 0)
            .put_short("PotionId", -1)
            .put_short("PotionType", -1)
            .put_list("Items", vec![]) // Empty list (NbtList.EMPTY in Java)
            .build()
    }
}

/// Marker trait for blocks that want block entity tags in Bedrock chunks
pub trait BedrockChunkWantsBlockEntityTag {
    /// Creates the NBT tag for this block entity
    fn create_tag(
        &self,
        session: &GeyserSession,
        position: (i32, i32, i32),
        block_state: &BlockState,
    ) -> NbtMap;
}

impl BedrockChunkWantsBlockEntityTag for CauldronBlock {
    fn create_tag(
        &self,
        session: &GeyserSession,
        position: (i32, i32, i32),
        block_state: &BlockState,
    ) -> NbtMap {
        CauldronBlock::create_tag(self, session, position, block_state)
    }
}
