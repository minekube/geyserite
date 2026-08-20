//! Cauldron block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/CauldronBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/CauldronBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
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
    /// * `position` - The position of the block (x, y, z)
    /// * `block_state` - The block state
    ///
    /// # Returns
    /// The NBT map for the cauldron block entity
    ///
    /// Note: Java's `CauldronBlock#createTag(GeyserSession, Vector3i, BlockState)` also takes a
    /// `GeyserSession`, but never uses it (the cauldron tag is a constant shape derived purely
    /// from `position`). This port drops that unused parameter - see
    /// [`BedrockChunkWantsBlockEntityTag`]'s doc comment for why the trait itself is
    /// session-free.
    pub fn create_tag(&self, position: (i32, i32, i32), _block_state: &BlockState) -> NbtMap {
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
///
/// Ported from: org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
///
/// Note: unlike Java's `createTag(GeyserSession, Vector3i, BlockState)`, this trait does not
/// take a `GeyserSession` parameter. Java only threads `session` through so implementors can
/// reach `session.getBlockMappings()`; in this port block/registry data is reached via the
/// global `BlockRegistries::*()` statics instead (the same pattern already established by
/// `crate::translator::level::block::entity::piston::is_piston_extended`/`is_sticky_piston`
/// and `BlockRegistries::lectern_has_book`), so no implementor actually needs a session
/// reference. This also keeps `JavaLevelChunkWithLightTranslator::translate_chunk` - the sole
/// caller of this trait - free of a `GeyserSession` dependency, which it deliberately doesn't
/// otherwise have (it's structured to be unit-testable without constructing a full session).
pub trait BedrockChunkWantsBlockEntityTag {
    /// Creates the NBT tag for this block entity
    fn create_tag(&self, position: (i32, i32, i32), block_state: &BlockState) -> NbtMap;
}

impl BedrockChunkWantsBlockEntityTag for CauldronBlock {
    fn create_tag(&self, position: (i32, i32, i32), block_state: &BlockState) -> NbtMap {
        CauldronBlock::create_tag(self, position, block_state)
    }
}
