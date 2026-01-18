//! Chest block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ChestBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::session::GeyserSession;

/// Chest block type
///
/// Handles double chests by updating block entities when the chest type is not single.
pub struct ChestBlock {
    /// Base block data
    base: Block,
}

impl ChestBlock {
    /// Creates a new chest block
    ///
    /// # Arguments
    /// * `java_identifier` - The Java identifier for this block (e.g. "minecraft:chest")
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

    /// Updates the block in the world
    ///
    /// For chest blocks, this handles double chest block entities by updating the
    /// block entity data when the chest type is not single.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `state` - The block state
    /// * `position` - The position of the block (x, y, z)
    pub fn update_block(
        &self,
        _session: &mut GeyserSession,
        state: &BlockState,
        _position: (i32, i32, i32),
    ) {
        // Call base update_block (no-op for now until Block trait system is complete)
        // super.updateBlock(session, state, position);

        // Check if this is a double chest
        if let Some(chest_type) = state.get_chest_type() {
            if chest_type != ChestType::Single {
                // TODO: Port block entity handling
                // NbtMapBuilder tagBuilder = BlockEntityTranslator.getConstantBedrockTag(
                //     BlockEntityType.CHEST, position.getX(), position.getY(), position.getZ());
                // BlockEntityUtils.getBlockEntityTranslator(BlockEntityType.CHEST)
                //     .translateTag(session, tagBuilder, null, state);
                // BlockEntityUtils.updateBlockEntity(session, tagBuilder.build(), position);
            }
        }
    }
}

/// Chest type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestType {
    /// Single chest
    Single,
    /// Left side of double chest
    Left,
    /// Right side of double chest
    Right,
}

// Placeholder implementation for BlockState methods
impl BlockState {
    /// Gets the chest type from this block state
    ///
    /// # Returns
    /// The chest type if this is a chest block, None otherwise
    pub fn get_chest_type(&self) -> Option<ChestType> {
        // TODO: Implement when property system is complete
        // Would look up Properties.CHEST_TYPE in the state's properties
        None
    }
}
