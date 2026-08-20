//! Per-session cache of resolved default item data components
//!
//! Ported from: org/geysermc/geyser/session/cache/ComponentCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ComponentCache.java
//!
//! # What's wired up, and what isn't
//!
//! This is genuinely reachable through the real session lifecycle:
//! - [`DataComponentRegistryPopulator::load_resolvable_components`] runs at real server startup
//!   (`Registries::load()`, called from `Geyser::start()`/`reload_geyser()`).
//! - [`ComponentCache::resolve_components`] runs once per real session, at the same point Java
//!   does - `JavaFinishConfigurationTranslator`'s `session.getComponentCache().resolveComponents()`
//!   call, ported to `translator::protocol::java::finish_configuration`'s `translate()` (see that
//!   file). This is exercised by `finish_configuration.rs`'s existing tests and by
//!   `e2e/auto-client/converge.sh --mock`, both of which drive a real session through the
//!   configuration-to-play transition.
//!
//! What is **not** wired up: nothing yet reads resolved values back out of this cache during
//! real item translation. Java's `Item.gatherComponents`/`Item.getComponent` (the methods that
//! actually consult `ComponentCache.getResolvedComponents`) merge a resolved item's components
//! into a `DataComponents` map that already holds *static default* components loaded from
//! `mappings/item_data_components.json`. This port has neither of those - see
//! `registry::populator::data_component_registry_populator`'s module doc comment for the full
//! audit of why that's a separate, larger, not-yet-ported piece of infrastructure (this port's
//! `Item` struct has no base `DataComponents` map or gather/merge step at all;
//! `inventory::item_stack::ItemComponents` is populated straight from wire component patches).
//! [`ComponentCache::get_resolved_component`] exists as the eventual consumer entry point (mirrors
//! `ComponentCache.getResolvedComponents(Item)` exactly), ready for that follow-up work.

use std::collections::HashMap;

use crate::item::ResolvedComponentValue;
use crate::registry::populator::data_component_registry_populator::resolvable_component_entries;
use crate::session::cache::RegistryCache;

/// Resolved default data components for vanilla items, keyed by Java identifier (e.g.
/// `"minecraft:redstone"`).
///
/// Ported from: `org/geysermc/geyser/session/cache/ComponentCache.java`. Java keys its
/// `Reference2ObjectMap<Item, DataComponents>` by `Item` object identity; this port keys by
/// Java identifier string instead, since [`crate::item::items::all_items`] hands out fresh
/// `Arc<Item>` clones rather than a stable object identity to key a map by, and the identifier is
/// already the natural join key `resolvable_components_for_item` uses (see that function's doc
/// comment for why identifier rather than `java_id()`).
#[derive(Debug, Default)]
pub struct ComponentCache {
    resolved: HashMap<String, HashMap<String, ResolvedComponentValue>>,
}

impl ComponentCache {
    /// Creates an empty cache. Matches `new ComponentCache(session)` - unlike Java, this port's
    /// cache doesn't need to hold a `session` reference itself, since
    /// [`Self::resolve_components`] takes the session's [`RegistryCache`] as a parameter instead
    /// (following this port's existing convention of session caches taking dependencies as
    /// method arguments rather than storing a `&GeyserSession` - see e.g. `TagCache`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves every vanilla item's resolvable default components against `registries`.
    ///
    /// Ported from: `ComponentCache.resolveComponents()`. Called once the session finishes the
    /// configuration phase (see this module's doc comment for the real call site). Iterates
    /// [`resolvable_component_entries`] rather than `crate::item::all_items()` - see that
    /// function's doc comment for why.
    pub fn resolve_components(&mut self, registries: &RegistryCache) {
        self.resolved.clear();

        for (identifier, components) in resolvable_component_entries() {
            let mut resolved = HashMap::with_capacity(components.len());
            for component in components {
                if let Some((key, value)) = component.resolve(registries) {
                    resolved.insert(key.to_string(), value);
                }
            }
            self.resolved.insert(identifier.to_string(), resolved);
        }

        tracing::debug!(
            "Resolved data components for {} items",
            self.resolved.len()
        );
    }

    /// Returns the resolved value of a specific data component (e.g.
    /// `"minecraft:provides_trim_material"`) for a specific vanilla item, or `None` if
    /// [`Self::resolve_components`] hasn't run yet, the item has no resolvable components, or
    /// this particular component couldn't be resolved (see
    /// [`ResolvableComponent::resolve`]'s doc comment for when that happens).
    ///
    /// Ported from: `ComponentCache.getResolvedComponents(Item)`, narrowed to a single component
    /// key rather than returning the whole `DataComponents` map - this port has no
    /// `Item.gatherComponents`-equivalent full-map consumer yet (see this module's doc comment),
    /// so there's nothing that needs the whole-map shape today.
    pub fn get_resolved_component(
        &self,
        java_identifier: &str,
        component_key: &str,
    ) -> Option<&ResolvedComponentValue> {
        self.resolved.get(java_identifier)?.get(component_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry_cache::TrimMaterial;

    #[test]
    fn test_resolve_components_resolves_real_item_against_registry_cache() {
        crate::registry::populator::DataComponentRegistryPopulator::load_resolvable_components();

        let mut registries = RegistryCache::new();
        registries.load_trim_materials(vec![(
            "redstone".to_string(),
            7,
            TrimMaterial {
                id: String::new(),
                registry_id: 0,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);

        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);

        let resolved = cache
            .get_resolved_component("minecraft:redstone", "minecraft:provides_trim_material")
            .expect("redstone provides a trim material");
        assert_eq!(resolved, &ResolvedComponentValue::Holder(7));
    }

    #[test]
    fn test_get_resolved_component_before_resolve_is_none() {
        let cache = ComponentCache::new();
        assert!(cache
            .get_resolved_component("minecraft:redstone", "minecraft:provides_trim_material")
            .is_none());
    }

    #[test]
    fn test_resolve_components_skips_items_without_resolvable_components() {
        crate::registry::populator::DataComponentRegistryPopulator::load_resolvable_components();

        let registries = RegistryCache::new();
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);

        // `minecraft:dirt` has no resolvable components at all.
        assert!(cache
            .get_resolved_component("minecraft:dirt", "minecraft:provides_trim_material")
            .is_none());
    }

    #[test]
    fn test_resolve_components_is_idempotent_across_calls() {
        crate::registry::populator::DataComponentRegistryPopulator::load_resolvable_components();

        let mut registries = RegistryCache::new();
        registries.load_trim_materials(vec![(
            "redstone".to_string(),
            7,
            TrimMaterial {
                id: String::new(),
                registry_id: 0,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);

        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);
        cache.resolve_components(&registries);

        assert_eq!(
            cache.get_resolved_component("minecraft:redstone", "minecraft:provides_trim_material"),
            Some(&ResolvedComponentValue::Holder(7))
        );
    }
}
