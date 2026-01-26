//! Main registries coordinator
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module provides a central access point for all registries and
//! coordinates their initialization.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;
use std::collections::HashMap;
use uuid::Uuid;
use once_cell::sync::Lazy;

use super::{BiomeDefinitions, BiomeIdentifiers, BlockRegistries, BlockRegistryPopulator, EffectRegistries, EntityRegistries, ItemRegistries, ParticleRegistries, SoundRegistries};
use crate::pack::ResourcePackHolder;

/// Global flag to track if registries have been loaded
static LOADED: AtomicBool = AtomicBool::new(false);

/// Simple resource pack registry (stub)
pub struct ResourcePackRegistry {
    packs: RwLock<HashMap<Uuid, ResourcePackHolder>>,
    loaded: AtomicBool,
}

impl ResourcePackRegistry {
    fn new() -> Self {
        Self {
            packs: RwLock::new(HashMap::new()),
            loaded: AtomicBool::new(false),
        }
    }

    pub fn insert(&self, uuid: Uuid, holder: ResourcePackHolder) {
        self.packs.write().unwrap().insert(uuid, holder);
    }

    pub fn remove(&self, uuid: &Uuid) {
        self.packs.write().unwrap().remove(uuid);
    }

    pub fn get(&self) -> std::sync::RwLockReadGuard<HashMap<Uuid, ResourcePackHolder>> {
        self.packs.read().unwrap()
    }

    pub fn get_mut(&self) -> std::sync::RwLockWriteGuard<HashMap<Uuid, ResourcePackHolder>> {
        self.packs.write().unwrap()
    }

    pub fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Acquire)
    }
}

static RESOURCE_PACK_REGISTRY: Lazy<ResourcePackRegistry> = Lazy::new(|| ResourcePackRegistry::new());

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

        // Load biome identifier mappings and definitions
        BiomeIdentifiers::load();
        BiomeDefinitions::load();

        // Load other sub-registries
        ItemRegistries::load();
        EntityRegistries::load();
        SoundRegistries::load();
        ParticleRegistries::load();
        EffectRegistries::load();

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

    /// Get the particle registries
    pub fn particles() -> &'static ParticleRegistries {
        static INSTANCE: ParticleRegistries = ParticleRegistries;
        &INSTANCE
    }

    /// Get the effect registries
    pub fn effects() -> &'static EffectRegistries {
        static INSTANCE: EffectRegistries = EffectRegistries;
        &INSTANCE
    }

    /// Get the resource pack registry
    pub fn resource_packs() -> &'static ResourcePackRegistry {
        &RESOURCE_PACK_REGISTRY
    }

    /// Get a singleton instance for non-static method calls
    pub fn instance() -> &'static Self {
        static INSTANCE: Registries = Registries;
        &INSTANCE
    }

    /// Check if an item is a bundle item by Java ID
    ///
    /// Note: Java Geyser actually checks `stack.getBundleData() != null` to detect bundles,
    /// not item tags. The BundleCache.initialize() sets bundle data based on this method,
    /// then subsequent bundle checks use `GeyserItemStack.bundle_data().is_some()`.
    ///
    /// For proper detection, this needs the item ID -> is_bundle mapping from item_mappings.json
    /// or checking if the item has the BUNDLE_CONTENTS component capability.
    pub fn is_bundle_item(&self, _: i32) -> bool {
        // Proper implementation would load bundle item IDs from item_mappings.json
        // or check component capabilities. Currently returns false - bundle detection
        // works via components after the first bundle is received with BUNDLE_CONTENTS data.
        false
    }
}
