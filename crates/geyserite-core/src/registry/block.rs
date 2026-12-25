//! Block registries - manages block mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/BlockRegistries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/BlockRegistries.java
//!
//! This module contains:
//! - Java to Bedrock block state mappings
//! - Block identifier lookups
//! - Waterlogged block handling

use once_cell::sync::Lazy;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use super::custom_types::CustomSkull;
use super::types::{BedrockBlock, BlockMappings};
use super::{MappedRegistry, VersionedRegistry};
use crate::level::physics::BoundingBox;
use crate::translator::collision::block_collision::BlockCollision;

pub use crate::network::DEFAULT_BEDROCK_PROTOCOL;

/// Block registries holder
///
/// Based on Java's BlockRegistries class
pub struct BlockRegistries;

impl BlockRegistries {
    /// Versioned block mappings (protocol version specific)
    ///
    /// Based on BLOCKS in Java
    pub fn blocks() -> &'static VersionedRegistry<Arc<BlockMappings>> {
        static REGISTRY: Lazy<VersionedRegistry<Arc<BlockMappings>>> = Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// The player heads that the server owner has defined as blocks, by the hash of their skin
    pub fn custom_skulls() -> &'static MappedRegistry<String, Arc<CustomSkull>> {
        static REGISTRY: Lazy<MappedRegistry<String, Arc<CustomSkull>>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// The same, always in the same order
    pub fn sorted_custom_skulls() -> Vec<Arc<CustomSkull>> {
        let mut hashes = Self::custom_skulls().iter_keys();
        hashes.sort_unstable();
        hashes.iter().filter_map(|hash| Self::custom_skulls().get(hash)).collect()
    }

    /// Waterlogged block states (Java block state IDs that are waterlogged)
    pub fn waterlogged_states() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// The Java block states a click always does something with, so the item in the hand isn't used
    ///
    /// Ported from: `BlockRegistries.INTERACTIVE`
    pub fn interactive() -> &'static OnceLock<HashSet<i32>> {
        static REGISTRY: OnceLock<HashSet<i32>> = OnceLock::new();
        &REGISTRY
    }

    /// Like [`Self::interactive`], but only for players who may build
    ///
    /// Ported from: `BlockRegistries.INTERACTIVE_MAY_BUILD`
    pub fn interactive_may_build() -> &'static OnceLock<HashSet<i32>> {
        static REGISTRY: OnceLock<HashSet<i32>> = OnceLock::new();
        &REGISTRY
    }

    /// Get block mappings for a specific protocol version
    pub fn get_mappings(protocol_version: i32) -> Option<Arc<BlockMappings>> {
        Self::blocks().get(protocol_version)
    }

    /// Get block mappings for the default protocol version.
    ///
    /// Only for identifiers and states. Runtime IDs differ between versions, so whatever is
    /// sent to a client has to come from `GeyserSession::block_mappings()`.
    pub fn get_default_mappings() -> Option<Arc<BlockMappings>> {
        Self::get_mappings(DEFAULT_BEDROCK_PROTOCOL)
    }

    /// Get the Bedrock block for a Java block state ID
    pub fn get_bedrock_block(java_id: i32, protocol_version: i32) -> Option<BedrockBlock> {
        Self::get_mappings(protocol_version)
            .map(|mappings| mappings.get_bedrock_block(java_id).clone())
    }

    /// Block collision data indexed by Java block state ID
    ///
    /// Based on COLLISIONS in Java
    pub fn collisions() -> &'static MappedRegistry<i32, BlockCollision> {
        static REGISTRY: Lazy<MappedRegistry<i32, BlockCollision>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Get collision for a Java block state ID
    ///
    /// Returns None if the block has no collision (air, passthrough blocks)
    pub fn get_collision(block_id: i32) -> Option<BlockCollision> {
        Self::collisions().get(&block_id)
    }

    /// The outline of every Java block state, which is what the player can click. The boxes inside
    /// it are different from the ones of [`Self::collisions`] for many blocks.
    ///
    /// Ported from: `BlockRegistries.SHAPES`
    pub fn shapes() -> &'static OnceLock<Vec<Arc<[BoundingBox]>>> {
        static REGISTRY: OnceLock<Vec<Arc<[BoundingBox]>>> = OnceLock::new();
        &REGISTRY
    }

    /// Load all block registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the block palette NBT files.
    pub fn load() {
        // Initialize default block mappings with air
        Self::blocks().register(DEFAULT_BEDROCK_PROTOCOL, Arc::default());

        tracing::info!("Block registries initialized (skeleton - awaiting full data load)");

        // Note: Full block mappings require loading from resources/blocks/*.json and
        // block_palette.*.nbt files. This involves:
        // 1. Reading NBT data from Geyser's resource files (block_palette.nbt)
        // 2. Parsing block state definitions from blocks.json
        // 3. Building Java->Bedrock mappings (java_to_bedrock Vec)
        // See: BlockRegistryPopulator.java in Java Geyser for full loading logic.
    }
}
