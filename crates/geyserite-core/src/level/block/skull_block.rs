//! Skull block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/SkullBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/SkullBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::session::GeyserSession;

/// Skull block type
///
/// Handles player skulls with custom block definitions from the skull cache.
pub struct SkullBlock {
    /// Base block data
    base: Block,

    /// The type of skull
    skull_type: SkullType,
}

impl SkullBlock {
    /// Creates a new skull block
    ///
    /// # Arguments
    /// * `java_identifier` - The Java identifier for this block
    /// * `skull_type` - The type of skull
    /// * `builder` - The block builder with configuration
    pub fn new(java_identifier: String, skull_type: SkullType, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            skull_type,
        }
    }

    /// Gets the base block data
    pub fn base(&self) -> &Block {
        &self.base
    }

    /// Gets the skull type
    pub fn skull_type(&self) -> SkullType {
        self.skull_type
    }

    /// Sends a block update packet with custom skull handling
    ///
    /// For player skulls, checks if a custom block was defined in the skull cache
    /// and uses that definition instead.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `state` - The block state
    /// * `definition` - The block definition
    /// * `position` - The position of the block (x, y, z)
    pub fn send_block_update_packet(
        &self,
        _session: &mut GeyserSession,
        _state: &BlockState,
        definition: BlockDefinition,
        _position: (i32, i32, i32),
    ) -> BlockDefinition {
        let final_definition = definition;

        if self.skull_type == SkullType::Player {
            // The changed block was a player skull so check if a custom block was defined.
            // The SkullCache is implemented in session/cache/skull_cache.rs and provides:
            // - update_skull(position, state) to update/retrieve skull data at a position
            // - Skull.block_definition for custom block rendering
            //
            // Integration requires:
            // 1. Session to expose skull_cache() getter
            // 2. SkullCache.update_skull() to return block definition when available
            // 3. Block state parsing to extract skull properties
            //
            // When implemented, custom player heads with texture data will render with
            // custom block definitions instead of the default skull block.
        }

        // The super.sendBlockUpdatePacket() call in Java sends the actual UpdateBlockPacket.
        // In Rust, the caller of this method is responsible for sending the packet using
        // the returned definition. This matches the Java pattern where the block definition
        // may be overridden before the packet is sent.
        final_definition
    }

    /// Checks for empty skulls
    ///
    /// Overridden to indicate this is not an empty skull.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `state` - The block state
    /// * `position` - The position of the block (x, y, z)
    pub fn check_for_empty_skull(
        &self,
        _session: &GeyserSession,
        _state: &BlockState,
        _position: (i32, i32, i32),
    ) {
        // It's not an empty skull.
    }
}

/// Type of skull block
///
/// Enum order matches Java Edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkullType {
    /// Skeleton skull
    Skeleton = 0,

    /// Wither skeleton skull
    WitherSkeleton = 1,

    /// Player head
    Player = 3,

    /// Zombie head
    Zombie = 2,

    /// Creeper head
    Creeper = 4,

    /// Piglin head
    Piglin = 6,

    /// Dragon head
    Dragon = 5,
}

impl SkullType {
    /// Gets the Bedrock ID for this skull type
    pub fn bedrock_id(&self) -> i32 {
        *self as i32
    }
}

/// Bedrock block definition reference
///
/// Identifies a specific block state in the Bedrock runtime block palette.
/// Used in UpdateBlockPacket to specify which block to render.
#[derive(Clone, Copy)]
pub struct BlockDefinition;
