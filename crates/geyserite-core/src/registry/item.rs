//! Item registries - manages item mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (item-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock item ID mappings
//! - Item identifier lookups
//! - Version-specific item data

use once_cell::sync::Lazy;
use std::sync::OnceLock;

use super::{ListRegistry, MappedRegistry, VersionedRegistry};
use super::types::{ItemMapping, ItemMappings};

/// Global item mappings populated during initialization
static ITEM_MAPPINGS: OnceLock<crate::translator::item::ItemMappings> = OnceLock::new();

/// Item registries holder
///
/// Based on item-related registries in Java's Registries class
pub struct ItemRegistries;

impl ItemRegistries {
    /// Java items ordered by network ID
    ///
    /// Based on JAVA_ITEMS in Java
    pub fn java_items() -> &'static ListRegistry<ItemMapping> {
        static REGISTRY: Lazy<ListRegistry<ItemMapping>> = Lazy::new(ListRegistry::new);
        &REGISTRY
    }

    /// Java item identifier to item mapping
    ///
    /// Based on JAVA_ITEM_IDENTIFIERS in Java
    pub fn java_item_identifiers() -> &'static MappedRegistry<String, ItemMapping> {
        static REGISTRY: Lazy<MappedRegistry<String, ItemMapping>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Versioned item mappings (protocol version specific)
    ///
    /// Based on ITEMS in Java
    pub fn items() -> &'static VersionedRegistry<ItemMappings> {
        static REGISTRY: Lazy<VersionedRegistry<ItemMappings>> = Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Bedrock item runtime ID to Java item ID
    pub fn bedrock_to_java() -> &'static VersionedRegistry<MappedRegistry<i32, i32>> {
        static REGISTRY: Lazy<VersionedRegistry<MappedRegistry<i32, i32>>> =
            Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Get item mappings for a specific protocol version
    pub fn get_mappings(protocol_version: i32) -> Option<ItemMappings> {
        Self::items().get(protocol_version)
    }

    /// Get item mappings for the default protocol version
    pub fn get_default_mappings() -> Option<ItemMappings> {
        use super::DEFAULT_BEDROCK_PROTOCOL;
        Self::get_mappings(DEFAULT_BEDROCK_PROTOCOL)
    }

    /// Load all item registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        use super::populator::item::populate_item_mappings;

        match populate_item_mappings() {
            Ok(mappings) => {
                let count = mappings.len();
                let _ = ITEM_MAPPINGS.set(mappings);
                tracing::info!("Item registries loaded successfully ({} items)", count);
            }
            Err(e) => {
                tracing::error!("Failed to load item registries: {}", e);
            }
        }
    }

    /// Get the globally populated item mappings
    pub fn get_populated_mappings() -> Option<&'static crate::translator::item::ItemMappings> {
        ITEM_MAPPINGS.get()
    }
}
