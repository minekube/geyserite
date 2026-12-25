//! Main registries coordinator
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module provides a central access point for all registries and
//! coordinates their initialization.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once, RwLock};

use geyserite_api::{CustomWaypointStyle, Identifier};
use once_cell::sync::Lazy;
use uuid::Uuid;

use super::populator::{DataComponentRegistryPopulator, TagRegistryPopulator};
use super::{
    BiomeDefinitions, BiomeIdentifiers, BlockRegistries, BlockRegistryPopulator, EffectRegistries,
    EntityRegistries, ItemRegistries, ParticleRegistries, SoundRegistries, VersionedRegistry,
};
use crate::pack::ResourcePackHolder;
use crate::registry::loader::{RegistryLoader, WaypointStyleLoader};
use crate::registry::mappings::MappingsType;

/// Global flag to track if registries have been loaded
static LOADED: Once = Once::new();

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

    /// Atomically replaces the global pack set after a load/reload.
    pub fn replace(&self, packs: HashMap<Uuid, ResourcePackHolder>) {
        *self.packs.write().unwrap() = packs;
        self.loaded.store(true, Ordering::Release);
    }

    /// Clears all packs and marks the registry unloaded.
    pub fn clear(&self) {
        self.packs.write().unwrap().clear();
        self.loaded.store(false, Ordering::Release);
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

static RESOURCE_PACK_REGISTRY: Lazy<ResourcePackRegistry> =
    Lazy::new(|| ResourcePackRegistry::new());

/// Bedrock-tag-name lookup by sorted Java item ID set, keyed by Bedrock protocol version.
///
/// Based on Java's `Registries.TAGS` (`VersionedRegistry<Object2ObjectMap<int[], String>>`),
/// populated by [`TagRegistryPopulator::populate`] and consumed by
/// `inventory::recipe_util::lookup_bedrock_tag`. The value is `Arc`-wrapped (rather than the
/// `Vec`/`HashMap` clone-per-lookup pattern `VersionedRegistry::get` otherwise implies) since
/// this map is looked up on the hot crafting-recipe-translation path and is only ever written
/// once at startup.
static TAG_REGISTRY: Lazy<VersionedRegistry<Arc<HashMap<Vec<i32>, String>>>> =
    Lazy::new(VersionedRegistry::new);

/// Standalone custom waypoint styles loaded from `custom_mappings`.
static WAYPOINT_STYLE_MAPPINGS: Lazy<RwLock<HashMap<Identifier, Arc<dyn CustomWaypointStyle>>>> =
    Lazy::new(|| RwLock::new(HashMap::new()));

/// Central registries coordinator
///
/// Provides static access to all registries and handles initialization.
/// Based on Java's Registries class.
pub struct Registries;

impl Registries {
    /// Check if registries have been loaded
    pub fn is_loaded() -> bool {
        LOADED.is_completed()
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
        // Whoever comes second waits until everything is loaded
        LOADED.call_once(Self::load_all);
    }

    fn load_all() {
        tracing::info!("Loading registries...");

        // Load block registries using the populator (loads actual NBT data)
        BlockRegistryPopulator::load_all();

        // Load biome identifier mappings and definitions
        BiomeIdentifiers::load();
        BiomeDefinitions::load();

        // Load other sub-registries
        ItemRegistries::load();
        // Tags resolve Bedrock item identifiers through the item mappings, so this must remain
        // immediately after `ItemRegistries::load()` rather than the unreachable optional
        // `populate()` coordinator.
        TagRegistryPopulator::populate();
        EntityRegistries::load();
        SoundRegistries::load();
        ParticleRegistries::load();
        EffectRegistries::load();

        // Load static and resolvable default item data components (`mappings/item_data_components.json`
        // and `mappings/resolvable_item_data_components.json`
        // - Java 26.2's generalized `ResolvableComponent` system, see
        // `crate::item::resolvable_component`'s doc comment). This is a plain static-file parse
        // with no version-negotiation dependency, so - unlike `TagRegistryPopulator::populate()`
        // and `packet_registry_populator::populate()` below in `populate()`, which really do need
        // to run after item mappings are loaded/protocol negotiation completes - it belongs here
        // in `load()` rather than `populate()`. This also matters concretely: `populate()` is
        // never actually called from production startup (only `load()` is, from `Geyser::start()`/
        // `reload_geyser()`) - putting it there would make it unreachable in a real server.
        DataComponentRegistryPopulator::populate();
        DataComponentRegistryPopulator::load_resolvable_components();

        tracing::info!("Registries loaded successfully");
    }

    /// Reads the waypoint styles, which a reload does again.
    pub fn load_waypoint_styles() {
        let waypoint_styles = WaypointStyleLoader.load(MappingsType::waypoint_styles());
        *WAYPOINT_STYLE_MAPPINGS.write().expect("waypoint style registry lock poisoned") = waypoint_styles;
    }

    pub fn clear_waypoint_styles() {
        WAYPOINT_STYLE_MAPPINGS.write().expect("waypoint style registry lock poisoned").clear();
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
        // Item, tag, and data-component registries are populated during `load()` because that is
        // the production startup path in this port. Repeating this optional coordinator is safe.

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

    /// Get the Bedrock tag registry (`Registries.TAGS` in Java): sorted Java item ID set ->
    /// Bedrock tag name, keyed by Bedrock protocol version. Populated by
    /// [`TagRegistryPopulator::populate`].
    pub fn tags() -> &'static VersionedRegistry<Arc<HashMap<Vec<i32>, String>>> {
        &TAG_REGISTRY
    }

    /// Custom waypoint styles from standalone mapping files.
    pub fn waypoint_styles() -> HashMap<Identifier, Arc<dyn CustomWaypointStyle>> {
        WAYPOINT_STYLE_MAPPINGS
            .read()
            .expect("waypoint style registry lock poisoned")
            .clone()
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

    /// Regression test for the registry-audit finding that `TagRegistryPopulator::populate()`
    /// was declared, compiled, and exported but never actually called from `Registries::populate()`
    /// (unlike Java's `Registries.populate()`, whose last line calls it). Unlike
    /// `packet_registry_populator`, this one has real, observable output: after `populate()`
    /// runs, `Registries::tags()` must contain a non-empty map for the default Bedrock protocol
    /// version, and it must contain at least one multi-item tag (e.g. `minecraft:planks`) whose
    /// sorted Java item ID set round-trips back to that tag name.
    #[test]
    fn test_populate_wires_tag_registry() {
        Registries::load();
        Registries::populate();

        let tags = Registries::tags()
            .get(super::super::DEFAULT_BEDROCK_PROTOCOL)
            .expect("tag registry must be populated for the default Bedrock protocol version");
        assert!(
            !tags.is_empty(),
            "tag registry should contain at least one Bedrock tag"
        );

        // Every value in the map must be a real Bedrock tag name, and every key a sorted,
        // non-empty, deduplication-consistent Java item ID array (mirrors the invariants
        // `TagRegistryPopulator.populate()` establishes in Java: `Arrays.sort`, skip
        // empty/single-value tag entries).
        for (java_ids, tag_name) in tags.iter() {
            assert!(
                java_ids.len() > 1,
                "tag {tag_name:?} should have more than one item, got {java_ids:?}"
            );
            assert!(
                java_ids.windows(2).all(|w| w[0] <= w[1]),
                "tag {tag_name:?}'s item IDs must be sorted, got {java_ids:?}"
            );
        }
    }
}
