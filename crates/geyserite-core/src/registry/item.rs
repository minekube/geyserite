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
use super::{ListRegistry, MappedRegistry, VersionedRegistry};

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
    pub fn items() -> &'static VersionedRegistry<Arc<crate::translator::item::ItemMappings>> {
        static REGISTRY: Lazy<VersionedRegistry<Arc<crate::translator::item::ItemMappings>>> =
            Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Bedrock item runtime ID to Java item ID
    pub fn bedrock_to_java() -> &'static VersionedRegistry<MappedRegistry<i32, i32>> {
        static REGISTRY: Lazy<VersionedRegistry<MappedRegistry<i32, i32>>> =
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

    /// Load all item registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        use super::populator::item::populate_item_mappings_by_protocol;
        use super::DEFAULT_BEDROCK_PROTOCOL;

        match populate_item_mappings_by_protocol() {
            Ok(versioned_mappings) => {
                let mut default_mappings = None;
                for (protocol_version, mappings) in versioned_mappings {
                    let mappings = Arc::new(mappings);
                    let reverse_mappings = MappedRegistry::new();
                    for mapping in mappings.iter() {
                        reverse_mappings.register(mapping.bedrock_runtime_id, mapping.java_id);
                    }
                    Self::bedrock_to_java().register(protocol_version, reverse_mappings);
                    Self::items().register(protocol_version, mappings.clone());

                    if protocol_version == DEFAULT_BEDROCK_PROTOCOL {
                        default_mappings = Some(mappings);
                    }
                }

                if let Some(mappings) = default_mappings {
                    let count = mappings.len();
                    let _ = ITEM_MAPPINGS.set(mappings);
                    tracing::info!(
                        "Item registries loaded successfully ({} default items)",
                        count
                    );
                } else {
                    tracing::error!(
                        "Item palette population did not produce v{}",
                        DEFAULT_BEDROCK_PROTOCOL
                    );
                }
            }
            Err(e) => {
                tracing::error!("Failed to load item registries: {}", e);
            }
        }
    }

    /// Get the globally populated item mappings
    pub fn get_populated_mappings() -> Option<&'static crate::translator::item::ItemMappings> {
        ITEM_MAPPINGS.get().map(Arc::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All Java `PaletteVersion` entries must be live in the Rust versioned registries, not just
    /// returned transiently by the populator. Network negotiation deliberately remains outside
    /// this registry test's scope.
    #[test]
    fn test_26_2_item_palettes_are_registered_by_protocol() {
        ItemRegistries::load();

        for protocol in [924, 944, 975, 1001, 2168, 2169, 2193, 2225, 2259] {
            assert!(
                ItemRegistries::get_mappings(protocol).is_some(),
                "v{protocol} item palette should be registered"
            );
            assert!(
                ItemRegistries::bedrock_to_java().contains(protocol),
                "v{protocol} reverse item palette should be registered"
            );
        }

        let old_mappings = ItemRegistries::get_mappings(944).expect("v944 mappings");
        let old = old_mappings
            .get_by_identifier("minecraft:sulfur")
            .expect("sulfur mapping");
        let native_mappings = ItemRegistries::get_mappings(1001).expect("v1001 mappings");
        let native = native_mappings
            .get_by_identifier("minecraft:sulfur")
            .expect("sulfur mapping");
        assert_eq!(old.bedrock_identifier, "minecraft:yellow_concrete");
        assert_eq!(native.bedrock_identifier, "minecraft:sulfur");
    }
}
