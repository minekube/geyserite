//! Chest block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ChestBlock.java

use crate::level::block::property::ChestType;
use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::level::physics::Direction;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;

/// Java identifiers for every `ChestBlock`-family block.
///
/// Mirrors every `new ChestBlock(...)` construction in
/// `org/geysermc/geyser/level/block/Blocks.java`: plain chest, trapped chest, and the eight
/// copper chest variants. All ten register their block-state properties in the identical
/// order (`HORIZONTAL_FACING` then `CHEST_TYPE` then `WATERLOGGED`), which is what lets
/// `BlockRegistryPopulator::register_bedrock_blocks` derive `CHEST_TYPE`/`HORIZONTAL_FACING`
/// for all of them the same way - see that function's chest derivation comment for the full
/// reasoning and the cross-checks backing it.
///
/// `minecraft:ender_chest` is deliberately excluded - it is a plain `Block`, not a
/// `ChestBlock`, and has no `CHEST_TYPE`/`HORIZONTAL_FACING` state at all.
pub const CHEST_BLOCK_IDENTIFIERS: &[&str] = &[
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:copper_chest",
    "minecraft:exposed_copper_chest",
    "minecraft:weathered_copper_chest",
    "minecraft:oxidized_copper_chest",
    "minecraft:waxed_copper_chest",
    "minecraft:waxed_exposed_copper_chest",
    "minecraft:waxed_weathered_copper_chest",
    "minecraft:waxed_oxidized_copper_chest",
];

/// Whether `identifier` names a `ChestBlock`-family block (see [`CHEST_BLOCK_IDENTIFIERS`]).
pub fn is_chest_block_identifier(identifier: &str) -> bool {
    CHEST_BLOCK_IDENTIFIERS.contains(&identifier)
}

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
        // Call base update_block (Block trait system handles base behavior)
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

// Extension methods for BlockState to support chest blocks
impl BlockState {
    /// Gets the chest type from this block state.
    ///
    /// # Returns
    /// The chest type if this is a `ChestBlock`-family state (see
    /// [`CHEST_BLOCK_IDENTIFIERS`]), `None` otherwise.
    ///
    /// In Java, this reads `Properties.CHEST_TYPE` off the block state
    /// (`blockState.getValue(Properties.CHEST_TYPE)`). This port has no generic
    /// per-property Java block state decoder, so `CHEST_TYPE` is derived directly from the
    /// raw combinatorial state ordering at block registry load time and looked up here via
    /// [`BlockRegistries::chest_type`] - see
    /// `BlockRegistryPopulator::register_bedrock_blocks`'s chest derivation comment for how.
    /// See: org/geysermc/geyser/level/block/property/Properties.java#CHEST_TYPE
    pub fn get_chest_type(&self) -> Option<ChestType> {
        BlockRegistries::chest_type().get(&self.java_id())
    }

    /// Gets the horizontal facing direction from this block state.
    ///
    /// # Returns
    /// The facing direction if this is a `ChestBlock`-family state (see
    /// [`CHEST_BLOCK_IDENTIFIERS`]), `None` otherwise.
    ///
    /// In Java, this reads `Properties.HORIZONTAL_FACING` off the block state
    /// (`blockState.getValue(Properties.HORIZONTAL_FACING)`). Same derivation approach and
    /// caveats as [`BlockState::get_chest_type`] - looked up via
    /// [`BlockRegistries::chest_horizontal_facing`].
    /// See: org/geysermc/geyser/level/block/property/Properties.java#HORIZONTAL_FACING
    pub fn get_chest_facing(&self) -> Option<Direction> {
        BlockRegistries::chest_horizontal_facing().get(&self.java_id())
    }
}
