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

use super::{MappedRegistry, VersionedRegistry};
use super::types::{BlockMapping, BlockMappings};

/// Block registries holder
///
/// Based on Java's BlockRegistries class
pub struct BlockRegistries;

impl BlockRegistries {
    /// Java block state ID to block mapping
    ///
    /// Based on JAVA_BLOCKS in Java
    pub fn java_blocks() -> &'static MappedRegistry<i32, BlockMapping> {
        static REGISTRY: Lazy<MappedRegistry<i32, BlockMapping>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Block identifier to Java block state ID
    ///
    /// Based on JAVA_IDENTIFIER_TO_ID in Java
    pub fn java_identifier_to_id() -> &'static MappedRegistry<String, i32> {
        static REGISTRY: Lazy<MappedRegistry<String, i32>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Versioned block mappings (protocol version specific)
    ///
    /// Based on BLOCKS in Java
    pub fn blocks() -> &'static VersionedRegistry<BlockMappings> {
        static REGISTRY: Lazy<VersionedRegistry<BlockMappings>> = Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Bedrock runtime ID to Java block state ID
    ///
    /// Based on BEDROCK_TO_JAVA_BLOCKS in Java
    pub fn bedrock_to_java() -> &'static VersionedRegistry<MappedRegistry<i32, i32>> {
        static REGISTRY: Lazy<VersionedRegistry<MappedRegistry<i32, i32>>> =
            Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Waterlogged block states (Java block state IDs that are waterlogged)
    pub fn waterlogged_states() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all block registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        // TODO: Load block mappings from resources/mappings/blocks.json
        // For now, registries are empty and will be populated later
        tracing::debug!("Block registries initialized (awaiting data)");
    }
}
