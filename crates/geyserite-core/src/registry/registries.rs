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

        // Matches Java's Registries.populate(), whose first line is
        // `PacketRegistryPopulator.populate();`. In this port that function is a documented
        // no-op (translators are dispatched statically instead of via a discovered registry -
        // see `registry::populator::packet_registry_populator`'s module doc comment), so calling
        // it here is behaviorally a no-op too, but keeps the call site matching Java's structure.
        super::populator::packet_registry_populator::populate();

        // Note: Block registry is already populated in load() via BlockRegistryPopulator
        // Item registry is populated from runtime_item_states.json in ItemRegistries::load()
        //
        // DataComponentRegistryPopulator and TagRegistryPopulator (Java calls both from
        // Registries.populate(), after PacketRegistryPopulator) are NOT called here: both are
        // real, documented gaps requiring not-yet-ported infrastructure (a missing 28K-line
        // mappings resource file + new registry storage for the former; a missing per-version
        // tag registry for the latter, whose one real consumer - `inventory::recipe_util` -
        // already has a documented, functionally-equivalent fallback that doesn't need it). See
        // `registry::populator::data_component_registry_populator` and
        // `registry::populator::tag_registry_populator` for the full audit findings.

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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression test for the registry-audit finding that `packet_registry_populator::populate()`
    /// was declared, compiled, and exported but never actually called from `Registries::populate()`
    /// (unlike Java's `Registries.populate()`, whose first line calls it). Doesn't assert any
    /// observable side effect - `populate()` is a documented no-op by design in this port (see its
    /// module doc comment) - just that `Registries::populate()` runs it without panicking, closing
    /// the "implemented but never invoked" gap structurally.
    #[test]
    fn test_populate_does_not_panic() {
        Registries::load();
        Registries::populate();
        assert!(Registries::is_loaded());
    }
}
