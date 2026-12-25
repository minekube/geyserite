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
use std::sync::{Arc, OnceLock};

use super::types::ItemMapping;
use super::{ListRegistry, VersionedRegistry};

/// Global item mappings populated during initialization
static ITEM_MAPPINGS: OnceLock<Arc<crate::translator::item::ItemMappings>> = OnceLock::new();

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

    /// Versioned item mappings (protocol version specific)
    ///
    /// Based on ITEMS in Java
    pub fn items() -> &'static VersionedRegistry<Arc<crate::translator::item::ItemMappings>> {
        static REGISTRY: Lazy<VersionedRegistry<Arc<crate::translator::item::ItemMappings>>> =
            Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Get item mappings for a specific protocol version
    pub fn get_mappings(protocol_version: i32) -> Option<Arc<crate::translator::item::ItemMappings>> {
        Self::items().get(protocol_version)
    }

    /// Get item mappings for the default protocol version
    pub fn get_default_mappings() -> Option<Arc<crate::translator::item::ItemMappings>> {
        use super::DEFAULT_BEDROCK_PROTOCOL;
        Self::get_mappings(DEFAULT_BEDROCK_PROTOCOL)
    }

    /// Loads the items of all Bedrock versions. The blocks have to be loaded before.
    pub fn load() {
        // Like Java, we don't start without them
        let versions = super::populator::populate_item_mappings_by_protocol()
            .unwrap_or_else(|error| panic!("{error}"));
        for (protocol_version, mappings) in versions {
            Self::items().register(protocol_version, Arc::new(mappings));
        }
        if let Some(mappings) = Self::get_default_mappings() {
            tracing::info!("Loaded {} items", mappings.len());
            let _ = ITEM_MAPPINGS.set(mappings);
        }
    }

    /// Get the globally populated item mappings
    pub fn get_populated_mappings() -> Option<&'static crate::translator::item::ItemMappings> {
        ITEM_MAPPINGS.get().map(Arc::as_ref)
    }
}
