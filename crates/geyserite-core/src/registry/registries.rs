//! Main registries coordinator
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module provides a central access point for all registries and
//! coordinates their initialization.

use std::sync::atomic::{AtomicBool, Ordering};

use super::{BiomeIdentifiers, BlockRegistries, BlockRegistryPopulator, EntityRegistries, ItemRegistries, SoundRegistries};

/// Global flag to track if registries have been loaded
static LOADED: AtomicBool = AtomicBool::new(false);

/// Central registries coordinator
///
/// Provides static access to all registries and handles initialization.
/// Based on Java's Registries class.
pub struct Registries;

impl Registries {
    /// Check if registries have been loaded
    pub fn is_loaded() -> bool {
        LOADED.load(Ordering::Acquire)
    }

    /// Load all registries
    ///
    /// This should be called once during Geyser initialization.
    /// Multiple calls are safe - subsequent calls are no-ops.
    ///
    /// # Example
    /// ```ignore
    /// Registries::load();
    /// assert!(Registries::is_loaded());
    /// ```
    pub fn load() {
        // Only load once
        if LOADED.swap(true, Ordering::AcqRel) {
            tracing::debug!("Registries already loaded, skipping");
            return;
        }

        tracing::info!("Loading registries...");

        // Load block registries using the populator (loads actual NBT data)
        BlockRegistryPopulator::load_all();

        // Load biome identifier mappings
        BiomeIdentifiers::load();

        // Load other sub-registries (skeletons for now)
        ItemRegistries::load();
        EntityRegistries::load();
        SoundRegistries::load();

        tracing::info!("Registries loaded successfully");
    }

    /// Populate registries with version-specific data
    ///
    /// This should be called after load() and after protocol version
    /// negotiation is complete. Populates version-specific mappings.
    pub fn populate() {
        if !Self::is_loaded() {
            tracing::warn!("Attempted to populate registries before loading");
            Self::load();
        }

        tracing::debug!("Populating registries with version-specific data...");

        // Note: Block registry is already populated in load() via BlockRegistryPopulator
        // Item registry is populated from runtime_item_states.json in ItemRegistries::load()
        // Additional version-specific population (packet, tags) can be added here when needed

        tracing::debug!("Registry population complete");
    }

    // Re-export commonly used registry access methods for convenience

    /// Get the block registries
    pub fn blocks() -> &'static BlockRegistries {
        static INSTANCE: BlockRegistries = BlockRegistries;
        &INSTANCE
    }

    /// Get the item registries
    pub fn items() -> &'static ItemRegistries {
        static INSTANCE: ItemRegistries = ItemRegistries;
        &INSTANCE
    }

    /// Get the entity registries
    pub fn entities() -> &'static EntityRegistries {
        static INSTANCE: EntityRegistries = EntityRegistries;
        &INSTANCE
    }

    /// Get the sound registries
    pub fn sounds() -> &'static SoundRegistries {
        static INSTANCE: SoundRegistries = SoundRegistries;
        &INSTANCE
    }

    /// Get a singleton instance for non-static method calls
    pub fn instance() -> &'static Self {
        static INSTANCE: Registries = Registries;
        &INSTANCE
    }

    /// Check if an item is a bundle item
    ///
    /// TODO: When full item tag loading is implemented, this should check
    /// if the item has the BUNDLES tag. For now, we check against known bundle IDs.
    /// Bundle items in Minecraft 1.21+:
    /// - minecraft:bundle (ID varies by version)
    /// - minecraft:white_bundle, minecraft:orange_bundle, etc. (colored bundles)
    pub fn is_bundle_item(&self, _java_id: i32) -> bool {
        // TODO: Implement proper item tag checking
        // For now, return false until we have the full item mappings loaded
        // The bundle cache will still work, it just won't auto-detect bundles
        // from item IDs. Bundles can be detected from their components instead.
        false
    }
}
