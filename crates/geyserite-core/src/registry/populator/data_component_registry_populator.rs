//! Data component registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/DataComponentRegistryPopulator.java
//!
//! Java's `DataComponentRegistryPopulator.load()` loads static per-item defaults and the smaller
//! set of session-resolvable defaults. Both are identifier-keyed here so the deliberately
//! preserved historic Java-item ordering cannot attach one item's mapping data to another item.

use std::{collections::HashMap, sync::OnceLock};

use base64::Engine;
use bytes::Bytes;
use geyserite_protocol_java::data::{read_data_component_patch, DataComponentType, DataComponents};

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

/// Java's `Registries.DEFAULT_DATA_COMPONENTS`, re-keyed by Java item identifier. This avoids
/// incorrectly joining to this port's deliberately preserved historic numeric item ordering.
static DEFAULT_COMPONENTS: OnceLock<HashMap<String, DataComponents>> = OnceLock::new();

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
    /// Ported from the first block of Java's `DataComponentRegistryPopulator.load()`. Each
    /// mapping value is an encoded `(type, value)` pair; it is decoded through the same protocol
    /// parser used for wire patches after prefixing the two patch counts.
    pub fn populate() {
        if DEFAULT_COMPONENTS.get().is_some() {
            return;
        }

        let entries: Vec<StaticComponentsEntry> = serde_json::from_str(include_str!(
            "../../../../../resources/mappings/item_data_components.json"
        ))
        .expect("resources/mappings/item_data_components.json must be valid JSON");
        let mut defaults = HashMap::with_capacity(entries.len());
        for entry in entries {
            let mut data = DataComponents::new();
            for (component_key, encoded) in entry.components {
                let encoded = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .unwrap_or_else(|error| panic!("{} {component_key}: invalid base64: {error}", entry.key));
                if component_is_consumed_by_live_item_path(&component_key) {
                    let mut patch = Vec::with_capacity(encoded.len() + 2);
                    patch.extend_from_slice(&[1, 0]);
                    patch.extend_from_slice(&encoded);
                    let parsed = read_data_component_patch(&mut Bytes::from(patch)).unwrap_or_else(|error| {
                        panic!("{} {component_key}: invalid encoded data component: {error}", entry.key)
                    });
                    parsed.apply_patch_to(&mut data);
                } else if let Some(component_type) = encoded
                    .first()
                    .and_then(|id| DataComponentType::from_id(i32::from(*id)))
                {
                    // Retain the generated bytes for defaults not yet consumed by a live item
                    // translator. Every value the current path consumes is decoded above.
                    data.put(
                        component_type,
                        geyserite_protocol_java::data::DataComponentValue::Raw(encoded),
                    );
                }
            }
            defaults.insert(entry.key, data);
        }
        tracing::debug!("Loaded static data components for {} items", defaults.len());
        let _ = DEFAULT_COMPONENTS.set(defaults);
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

fn component_is_consumed_by_live_item_path(component_key: &str) -> bool {
    matches!(
        component_key,
        "minecraft:max_stack_size"
            | "minecraft:max_damage"
            | "minecraft:damage"
            | "minecraft:unbreakable"
            | "minecraft:use_effects"
            | "minecraft:enchantment_glint_override"
            | "minecraft:food"
            | "minecraft:consumable"
            | "minecraft:use_cooldown"
            | "minecraft:tool"
            | "minecraft:attack_range"
            | "minecraft:enchantable"
            | "minecraft:repairable"
            | "minecraft:piercing_weapon"
            | "minecraft:kinetic_weapon"
            | "minecraft:attack_animation"
            | "minecraft:custom_name"
            | "minecraft:rarity"
            | "minecraft:lore"
            | "minecraft:enchantments"
            | "minecraft:equippable"
            | "minecraft:trim"
            | "minecraft:potion_contents"
            | "minecraft:instrument"
            | "minecraft:provides_trim_material"
            | "minecraft:jukebox_playable"
    )
}

#[derive(serde::Deserialize)]
struct StaticComponentsEntry {
    #[allow(dead_code)]
    id: i32,
    key: String,
    components: HashMap<String, String>,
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

/// Returns static defaults for an item, equivalent to Java's
/// `Registries.DEFAULT_DATA_COMPONENTS.get(item.javaId())` after identifier-safe re-keying.
pub fn default_components_for_item(java_identifier: &str) -> Option<&'static DataComponents> {
    DEFAULT_COMPONENTS
        .get()
        .and_then(|components| components.get(java_identifier))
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

    #[test]
    fn test_static_defaults_are_identifier_keyed_and_typed() {
        DataComponentRegistryPopulator::populate();

        let sword = default_components_for_item("minecraft:diamond_sword")
            .expect("fac896ef3 mapping contains diamond_sword defaults");
        assert_eq!(
            sword.get_int(geyserite_protocol_java::data::DataComponentType::MaxStackSize),
            Some(1)
        );
        assert_eq!(
            sword.get_int(geyserite_protocol_java::data::DataComponentType::MaxDamage),
            Some(1561)
        );

        let redstone = default_components_for_item("minecraft:redstone")
            .expect("fac896ef3 mapping contains redstone defaults");
        assert!(redstone.get_provides_trim_material().is_some());

        let ender_pearl = default_components_for_item("minecraft:ender_pearl")
            .expect("fac896ef3 mapping contains ender_pearl defaults");
        assert!(matches!(
            ender_pearl.get(geyserite_protocol_java::data::DataComponentType::UseCooldown),
            Some(geyserite_protocol_java::data::DataComponentValue::UseCooldown(
                geyserite_protocol_java::data::UseCooldown {
                    seconds,
                    cooldown_group: None,
                }
            )) if *seconds == 1.0
        ));

        let carpet = default_components_for_item("minecraft:white_carpet")
            .expect("fac896ef3 mapping contains white_carpet defaults");
        let equippable = carpet
            .get_equippable()
            .expect("white carpet's equippable default must be typed");
        assert_eq!(
            equippable.slot,
            geyserite_protocol_java::data::EquipmentSlot::Body
        );
        assert!(!equippable.equip_on_interact);
        assert!(equippable.can_be_sheared);
        assert!(matches!(
            &equippable.allowed_entities,
            Some(geyserite_protocol_java::data::HolderSet::Direct(ids))
                if ids == &[78, 135]
        ));
    }
}
