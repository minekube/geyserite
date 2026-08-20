//! Data component registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//!
//! # Implementation status
//!
//! Java's `DataComponentRegistryPopulator.load()` does two things: (1) loads every item's static
//! *default* data components from `mappings/item_data_components.json` into
//! `Registries.DEFAULT_DATA_COMPONENTS`, and (2) loads every item's *resolvable* default
//! components (component values that reference another, session-dependent Java registry - see
//! `crate::item::resolvable_component`'s doc comment) from
//! `mappings/resolvable_item_data_components.json` into
//! `Registries.RESOLVABLE_DEFAULT_DATA_COMPONENTS`.
//!
//! **(2) is ported here** - [`load_resolvable_components`] below, wired into real server startup
//! via `Registries::load()` (`registry/registries.rs`) and consumed by
//! [`crate::session::cache::component_cache::ComponentCache`] (see that module's doc comment for
//! the full reachability story: real startup load -> real per-session resolve on configuration
//! finish -> not yet consumed by real item translation, which is the next, separately-scoped
//! step).
//!
//! **(1) - `pub fn populate()` below - remains an intentional no-op.** This is a materially
//! larger, separate task: `mappings/item_data_components.json` (~28K lines, base64-encoded
//! per-component-type byte data covering all 104 `DataComponentType` variants) still hasn't been
//! copied into `resources/`, `Registries.DEFAULT_DATA_COMPONENTS`'s Rust storage equivalent
//! doesn't exist, and - critically - this port's `Item` struct
//! (`crate::item::types::Item`) has no `DataComponents baseComponents` field or
//! `gatherComponents`/`getComponent` equivalent at all (confirmed while building this file's
//! resolvable-component sibling: `crate::inventory::item_stack::ItemComponents` is a flat,
//! concretely-typed struct populated directly from wire component patches, not merged against
//! per-item static defaults the way Java's `Item.gatherComponents` does). Wiring (1) for real
//! would mean redesigning that merge path too, not just adding a loader - out of scope for this
//! pass. Not force-wired; see [`populate`]'s doc comment for what real work remains.
//!
//! `pub fn populate()`'s doc comment previously mis-scoped this whole file as blocked - re-audited
//! while porting the Java 26.2 diamond merge (`resolvable_item_data_components.json`, added by
//! `upstream/GeyserMC/mappings@efe0f2c`): (2) had no such blocker and is now ported.

use std::sync::OnceLock;

use crate::item::ResolvableComponent;

/// `Registries.RESOLVABLE_DEFAULT_DATA_COMPONENTS` equivalent: every vanilla item's resolvable
/// default components, keyed by Java identifier (e.g. `"minecraft:redstone"`) rather than
/// positional Java item ID.
///
/// Java indexes this list positionally by `Item.javaId()`, matching
/// `Registries.JAVA_ITEM_IDENTIFIERS`' (i.e. the real upstream Minecraft item registry) order.
/// This port's own `java_id()` (`crate::item::items`) does *not* match that order for
/// pre-existing items - `resources/mappings/items.json` deliberately preserves this port's older
/// item ordering across the `upstream/GeyserMC/mappings` pin bump that introduced this file (see
/// `upstream: bump GeyserMC/mappings 366baa68..efe0f2c (Java 26.1/26.2 data) (#122)`'s commit
/// message), to avoid silently reassigning every existing item's `java_id`. Concretely: the raw
/// `upstream/GeyserMC/mappings/resolvable_item_data_components.json` array's index 745 is
/// `minecraft:redstone` (verified against `upstream/GeyserMC/mappings/items.json` at the same
/// pin), but this port's `resources/mappings/items.json` has `minecraft:trapped_chest` at index
/// 745 - a raw positional copy would have silently attached the wrong item's resolvable
/// components. `resources/mappings/resolvable_item_data_components.json` is therefore *not* a
/// straight copy of the upstream file: it's re-keyed by Java identifier (joined against
/// `upstream/GeyserMC/mappings/items.json` at the same pin) so this loader can look entries up by
/// identifier - stable regardless of either side's positional ordering - instead of by index.
static RESOLVABLE_COMPONENTS: OnceLock<std::collections::HashMap<String, Vec<ResolvableComponent>>> =
    OnceLock::new();

/// Populates the data component registry with default item components
///
/// Data components define default properties for items like max stack size,
/// durability, enchantments, etc. These are loaded from a JSON file containing
/// base64-encoded component data for each item.
pub struct DataComponentRegistryPopulator;

impl DataComponentRegistryPopulator {
    /// Populates the *static default* data components registry
    /// (`Registries.DEFAULT_DATA_COMPONENTS`).
    ///
    /// This remains a no-op - see this file's module doc comment for exactly what's missing
    /// (`mappings/item_data_components.json` not yet copied in, no Rust storage equivalent, and
    /// no `Item.gatherComponents`-equivalent consumer to wire it into). Not called from
    /// `Registries::load()`/`populate()`.
    pub fn populate() {
        // See module doc comment: a real, separately-scoped task, not a shortcut taken here.
    }

    /// Loads `mappings/resolvable_item_data_components.json` into
    /// [`resolvable_components_for_item`]'s backing storage.
    ///
    /// Ported from: the `resolvableComponents` loading block of
    /// `DataComponentRegistryPopulator.load()` (the `try (InputStream stream =
    /// bootstrap.getResourceOrThrow("mappings/resolvable_item_data_components.json"))` block),
    /// and its `parseComponent(JsonObject)` helper.
    ///
    /// Idempotent - a second call is a no-op (matching `Registries::load()`'s own
    /// load-once-then-skip convention, since this is called from within it), rather than
    /// panicking, so tests that call this directly alongside a full `Registries::load()` don't
    /// need to coordinate ordering.
    pub fn load_resolvable_components() {
        if RESOLVABLE_COMPONENTS.get().is_some() {
            return;
        }

        let json = include_str!("../../../../../resources/mappings/resolvable_item_data_components.json");
        let parsed: serde_json::Value =
            serde_json::from_str(json).expect("resources/mappings/resolvable_item_data_components.json must be valid JSON");
        let entries = parsed
            .as_object()
            .expect("resolvable_item_data_components.json must be a JSON object keyed by item identifier");

        let mut result = std::collections::HashMap::with_capacity(entries.len());
        for (identifier, components_json) in entries {
            let components_json = components_json
                .as_array()
                .unwrap_or_else(|| panic!("{identifier}'s resolvable components must be a JSON array"));
            let components = components_json
                .iter()
                .map(|component| parse_component(identifier, component))
                .collect();
            result.insert(identifier.clone(), components);
        }

        tracing::debug!(
            "Loaded resolvable data components for {} items",
            result.len()
        );

        // Ignore the (impossible, given the `get().is_some()` guard above) race: another thread
        // winning `set()` first has already populated the same data.
        let _ = RESOLVABLE_COMPONENTS.set(result);
    }
}

/// Parses one entry of a `resolvable_item_data_components.json` item's component array.
///
/// Ported from: `DataComponentRegistryPopulator.parseComponent(JsonObject)`.
fn parse_component(identifier: &str, json: &serde_json::Value) -> ResolvableComponent {
    let component = json["component"]
        .as_str()
        .unwrap_or_else(|| panic!("{identifier}: resolvable component missing \"component\""))
        .to_string();
    let kind = json["type"]
        .as_str()
        .unwrap_or_else(|| panic!("{identifier}: resolvable component {component} missing \"type\""));

    match kind {
        "holder" => {
            let registry = json["registry"]
                .as_str()
                .unwrap_or_else(|| panic!("{identifier}: holder component {component} missing \"registry\""))
                .to_string();
            let reference = json["reference"]
                .as_str()
                .unwrap_or_else(|| panic!("{identifier}: holder component {component} missing \"reference\""))
                .to_string();
            let allows_direct_over_network = json["allows_direct_over_network"]
                .as_bool()
                .unwrap_or_else(|| panic!("{identifier}: holder component {component} missing \"allows_direct_over_network\""));

            if allows_direct_over_network {
                ResolvableComponent::Holder {
                    component,
                    registry,
                    reference,
                }
            } else {
                ResolvableComponent::HolderReference {
                    component,
                    registry,
                    reference,
                }
            }
        }
        "holder_set" => {
            let registry = json.get("registry").and_then(|v| v.as_str()).map(|s| s.to_string());
            let references = json
                .get("references")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|v| {
                            v.as_str()
                                .unwrap_or_else(|| panic!("{identifier}: holder_set component {component} has a non-string reference"))
                                .to_string()
                        })
                        .collect()
                })
                .unwrap_or_default();
            ResolvableComponent::HolderSet {
                component,
                registry,
                references,
            }
        }
        other => panic!("{identifier}: don't know how to parse resolvable component of type \"{other}\""),
    }
}

/// Matches Java's `Registries.RESOLVABLE_DEFAULT_DATA_COMPONENTS.get(javaId)` - the resolvable
/// default components for one item, or an empty slice if it has none (or
/// [`DataComponentRegistryPopulator::load_resolvable_components`] hasn't run yet, matching
/// `ListRegistry`'s default-empty-list behavior before Java's `Registries.populate()` runs).
///
/// Takes the item's Java identifier rather than its numeric `java_id()` - see
/// [`RESOLVABLE_COMPONENTS`]'s doc comment for why a positional/by-id lookup would be wrong here.
pub fn resolvable_components_for_item(java_identifier: &str) -> &'static [ResolvableComponent] {
    RESOLVABLE_COMPONENTS
        .get()
        .and_then(|map| map.get(java_identifier))
        .map(|v| v.as_slice())
        .unwrap_or(&[])
}

/// Every loaded `(item identifier, resolvable components)` entry - i.e. every item that actually
/// has resolvable default components at all.
///
/// Used by [`crate::session::cache::component_cache::ComponentCache::resolve_components`] instead
/// of iterating `Registries.JAVA_ITEMS` the way Java's `ComponentCache.resolveComponents()` does
/// (`for (Item item : Registries.JAVA_ITEMS.get())`, skipping items with
/// `resolvableComponents().isEmpty()`): this port's `crate::item::items` registry only holds
/// `Item` instances for a small subset of items that need custom Rust translation behavior (e.g.
/// `ArmorItem`, `PotionItem`) - not one per real Minecraft item the way Java's `Item` class does -
/// so most items with resolvable components (e.g. `minecraft:diamond`, `minecraft:wooden_spear`,
/// every music disc) have no corresponding `crate::item::items` entry to iterate at all. Iterating
/// this loader's own loaded map directly is equivalent to Java's loop *after* its
/// `resolvableComponents().isEmpty()` skip - the only items Java's loop does anything for - and
/// doesn't depend on this port separately having registered every vanilla item as an `Item`.
pub fn resolvable_component_entries()
-> impl Iterator<Item = (&'static str, &'static [ResolvableComponent])> {
    RESOLVABLE_COMPONENTS
        .get()
        .into_iter()
        .flat_map(|map| map.iter().map(|(identifier, components)| (identifier.as_str(), components.as_slice())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_resolvable_components_is_idempotent_and_reachable() {
        DataComponentRegistryPopulator::load_resolvable_components();
        DataComponentRegistryPopulator::load_resolvable_components();

        // A real, non-empty entry from resources/mappings/resolvable_item_data_components.json.
        let redstone = resolvable_components_for_item("minecraft:redstone");
        assert_eq!(redstone.len(), 1);
        assert!(matches!(
            &redstone[0],
            ResolvableComponent::Holder { component, registry, reference }
                if component == "minecraft:provides_trim_material"
                    && registry == "minecraft:trim_material"
                    && reference == "minecraft:redstone"
        ));
    }

    #[test]
    fn test_resolvable_components_for_unknown_item_is_empty() {
        DataComponentRegistryPopulator::load_resolvable_components();
        assert!(resolvable_components_for_item("minecraft:dirt").is_empty());
        assert!(resolvable_components_for_item("minecraft:does_not_exist").is_empty());
    }

    #[test]
    fn test_chicken_variant_holder_reference_parses_allows_direct_over_network_false() {
        DataComponentRegistryPopulator::load_resolvable_components();

        let blue_egg = resolvable_components_for_item("minecraft:blue_egg");
        assert_eq!(blue_egg.len(), 1);
        assert!(matches!(
            &blue_egg[0],
            ResolvableComponent::HolderReference { component, registry, reference }
                if component == "minecraft:chicken/variant"
                    && registry == "minecraft:chicken_variant"
                    && reference == "minecraft:cold"
        ));
    }

    #[test]
    fn test_damage_type_holder_reference_parses() {
        DataComponentRegistryPopulator::load_resolvable_components();

        let spear = resolvable_components_for_item("minecraft:wooden_spear");
        assert_eq!(spear.len(), 1);
        assert!(matches!(
            &spear[0],
            ResolvableComponent::HolderReference { component, registry, reference }
                if component == "minecraft:damage_type"
                    && registry == "minecraft:damage_type"
                    && reference == "minecraft:spear"
        ));
    }

    #[test]
    fn test_jukebox_playable_holder_parses() {
        DataComponentRegistryPopulator::load_resolvable_components();

        let disc = resolvable_components_for_item("minecraft:music_disc_13");
        assert_eq!(disc.len(), 1);
        assert!(matches!(
            &disc[0],
            ResolvableComponent::Holder { component, registry, .. }
                if component == "minecraft:jukebox_playable" && registry == "minecraft:jukebox_song"
        ));
    }
}
