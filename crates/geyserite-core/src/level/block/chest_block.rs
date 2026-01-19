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
                // Double chest block entity update
                // In Java, this creates a block entity tag with pairx, pairz, pairlead properties
                // that tell Bedrock where the other half of the chest is located.
                //
                // The DoubleChestBlockEntityTranslator in translator/level/block/entity/double_chest.rs
                // has the calculate_pair_position() logic ready, but it requires:
                // 1. Block state property parsing (Properties.CHEST_TYPE, Properties.HORIZONTAL_FACING)
                // 2. BlockEntityUtils.updateBlockEntity() to send the packet to Bedrock
                //
                // Currently blocked on the block state property system not being fully integrated.
                // Chests will function but may not visually connect in Bedrock until this is completed.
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

// Extension methods for BlockState to support chest blocks
impl BlockState {
    /// Gets the chest type from this block state
    ///
    /// # Returns
    /// The chest type if this is a chest block, None otherwise
    ///
    /// This method needs the block state property system to be fully integrated.
    /// In Java, this reads Properties.CHEST_TYPE from the block state.
    /// Currently returns None which causes all chests to be treated as single chests.
    /// See: org/geysermc/geyser/level/block/property/Properties.java#CHEST_TYPE
    pub fn get_chest_type(&self) -> Option<ChestType> {
        // Block state property lookup is not yet integrated.
        // When implemented, this will parse the chest_type property from the block state ID
        // using the block registry's property mappings.
        None
    }
}
