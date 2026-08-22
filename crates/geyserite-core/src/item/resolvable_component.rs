//! Default item data components that need session registry data to resolve
//!
//! Ported from:
//! - org/geysermc/geyser/item/components/resolvable/ResolvableComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderReferenceComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderSetComponent.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/components/resolvable
//!
//! Java 26.2 generalizes `ResolvableComponent` from a Custom Item API v2-only concept
//! (`NonVanillaCustomItemDefinition`, which this port intentionally does not implement - see
//! `CLAUDE.md`'s scope notes) to every vanilla item: some of an item's *default* data components
//! (loaded once at startup from `mappings/item_data_components.json`, per-item, not sent over the
//! wire) reference another Java registry - e.g. `minecraft:redstone` intrinsically
//! `provides_trim_material` = the `minecraft:redstone` entry of the `minecraft:trim_material`
//! registry. That registry is data-driven (sent by the backend server during the configuration
//! phase, see `RegistryCache`), so the reference can't be resolved into a concrete network ID
//! until a session actually has that data - hence "resolvable".
//!
//! This module ports the three concrete `ResolvableComponent<T>` shapes Java uses
//! (`resolvable_item_data_components.json`'s `"type"` field), each name-checked against
//! `DataComponentRegistryPopulator.parseComponent`:
//! - `"holder"` + `allows_direct_over_network: true` -> [`ResolvableHolderComponent`]:
//!   resolves to `Holder.ofId(numericId)`, i.e. just the registry network ID (or is dropped
//!   entirely if unresolved - `numericId == -1`).
//! - `"holder"` + `allows_direct_over_network: false` -> [`ResolvableHolderReferenceComponent`]:
//!   resolves to a plain `Integer`, which is *always* stored even when unresolved (Java's
//!   `Integer` autoboxing means `-1` is a non-null value, unlike the `Holder` case above).
//! - `"holder_set"` -> [`ResolvableHolderSetComponent`]: resolves to a `HolderSet` (a list of
//!   network IDs), or an empty set if no `registry` is present at all.
//!
//! The Minecraft data component key (e.g. `"minecraft:provides_trim_material"`) is kept as a
//! plain `String` rather than `geyserite_protocol_java::data::component::DataComponentType`:
//! that enum is numeric-id-lookup-only (`DataComponentType::from_id`), has no
//! key-string-to-variant lookup, and (per its own doc comment) some of its IDs have already
//! drifted from upstream Java - extending it is a separate, out-of-scope concern from resolving
//! these registry references. See [`crate::session::cache::component_cache::ComponentCache`]'s
//! doc comment for exactly what is (and isn't) wired up to consume these resolved values.

use crate::session::cache::RegistryCache;

/// A single default item data component whose value is a reference into another Java registry,
/// not yet resolved to a concrete network ID.
///
/// Mirrors Java's three `ResolvableComponent<T>` record implementations
/// (`ResolvableHolderComponent`/`ResolvableHolderReferenceComponent`/
/// `ResolvableHolderSetComponent`) as one enum, since Rust doesn't need Java's per-shape record
/// classes to carry the (small, uniform) field sets here.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvableComponent {
    /// `ResolvableHolderComponent<T>` - `"type": "holder"`, `"allows_direct_over_network": true`.
    Holder {
        /// The Minecraft data component key this resolves, e.g.
        /// `"minecraft:provides_trim_material"`.
        component: String,
        /// The Java registry key the reference lives in, e.g. `"minecraft:trim_material"`.
        registry: String,
        /// The referenced entry's key, e.g. `"minecraft:redstone"`.
        reference: String,
    },
    /// `ResolvableHolderReferenceComponent` - `"type": "holder"`,
    /// `"allows_direct_over_network": false`.
    HolderReference {
        component: String,
        registry: String,
        reference: String,
    },
    /// `ResolvableHolderSetComponent` - `"type": "holder_set"`.
    HolderSet {
        component: String,
        /// Absent when the Java `Optional<JavaRegistryKey<?>> registry` field is empty - resolves
        /// straight to an empty `HolderSet`, matching `ResolvableHolderSetComponent.resolve()`.
        registry: Option<String>,
        references: Vec<String>,
    },
}

/// The resolved output of a [`ResolvableComponent`] - Java's `Holder<T>` / `Integer` /
/// `HolderSet` return types, generalized into one enum since this port doesn't have a generic
/// `Holder<T>` abstraction (see the module doc comment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedComponentValue {
    /// `Holder.ofId(numericId)` - the resolved registry network ID.
    Holder(i32),
    /// The raw resolved registry network ID, or `-1` if unresolved (matches Java's
    /// `Integer`-autoboxed `-1` always being a non-null, always-stored value).
    HolderReference(i32),
    /// The resolved registry network IDs (individual entries may be `-1` if unresolved - Java's
    /// `HolderSet` does not filter these out), or empty if no registry was specified at all.
    HolderSet(Vec<i32>),
}

impl ResolvableComponent {
    /// The Minecraft data component key this entry resolves (e.g.
    /// `"minecraft:provides_trim_material"`).
    pub fn component_key(&self) -> &str {
        match self {
            Self::Holder { component, .. }
            | Self::HolderReference { component, .. }
            | Self::HolderSet { component, .. } => component,
        }
    }

    /// Resolves this component against a session's [`RegistryCache`], returning the data
    /// component key it resolves and its resolved value - or `None` if (and only if) this is a
    /// [`ResolvableComponent::Holder`] that couldn't be resolved at all, matching
    /// `ResolvableHolderComponent.resolve()`'s `numericId == -1 -> return null` early exit
    /// (`ResolvableComponent.resolve(JavaRegistryProvider, DataComponents)`'s
    /// `if (value != null) map.put(...)` guard).
    pub fn resolve(&self, registries: &RegistryCache) -> Option<(&str, ResolvedComponentValue)> {
        match self {
            Self::Holder {
                component,
                registry,
                reference,
            } => {
                let id = registries.resolvable_network_id(registry, reference);
                if id == -1 {
                    None
                } else {
                    Some((component, ResolvedComponentValue::Holder(id)))
                }
            }
            Self::HolderReference {
                component,
                registry,
                reference,
            } => {
                let id = registries.resolvable_network_id(registry, reference);
                Some((component, ResolvedComponentValue::HolderReference(id)))
            }
            Self::HolderSet {
                component,
                registry,
                references,
            } => {
                let ids = match registry {
                    Some(registry) => references
                        .iter()
                        .map(|reference| registries.resolvable_network_id(registry, reference))
                        .collect(),
                    None => Vec::new(),
                };
                Some((component, ResolvedComponentValue::HolderSet(ids)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry_cache::{DamageType, JukeboxSong, TrimMaterial};

    /// `key` is the full Java key (e.g. `"minecraft:redstone"`) - stored stripped of its
    /// `minecraft:` namespace, matching how `RegistryCache::trim_materials` is really populated
    /// (`Key.asMinimalString()`, see `RegistryCache`'s `TrimMaterial` doc comment and
    /// `resolvable_network_id`'s use of `as_minimal_string`).
    fn registries_with_trim_material(key: &str, network_id: i32) -> RegistryCache {
        let mut cache = RegistryCache::new();
        cache.load_trim_materials(vec![(
            key.strip_prefix("minecraft:").unwrap_or(key).to_string(),
            network_id,
            TrimMaterial {
                id: String::new(),
                registry_id: 0,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);
        cache
    }

    /// `provides_trim_material` on `minecraft:redstone` (`allows_direct_over_network: true`) -
    /// a real entry from `resources/mappings/resolvable_item_data_components.json`.
    #[test]
    fn test_holder_resolves_to_network_id() {
        let registries = registries_with_trim_material("minecraft:redstone", 7);
        let component = ResolvableComponent::Holder {
            component: "minecraft:provides_trim_material".to_string(),
            registry: "minecraft:trim_material".to_string(),
            reference: "minecraft:redstone".to_string(),
        };

        let (key, value) = component.resolve(&registries).expect("should resolve");
        assert_eq!(key, "minecraft:provides_trim_material");
        assert_eq!(value, ResolvedComponentValue::Holder(7));
    }

    /// Matches `ResolvableHolderComponent.resolve()`'s `numericId == -1 -> return null`: an
    /// unresolvable holder component is dropped, not stored as `Holder(-1)`.
    #[test]
    fn test_holder_returns_none_when_unresolvable() {
        let registries = registries_with_trim_material("minecraft:redstone", 7);
        let component = ResolvableComponent::Holder {
            component: "minecraft:provides_trim_material".to_string(),
            registry: "minecraft:trim_material".to_string(),
            reference: "minecraft:unknown_material".to_string(),
        };

        assert_eq!(component.resolve(&registries), None);
    }

    /// `chicken/variant` (`allows_direct_over_network: false`) always resolves to a value, even
    /// when unresolved - matches `ResolvableHolderReferenceComponent.resolve()` always
    /// returning a boxed (non-null) `Integer`.
    #[test]
    fn test_holder_reference_always_resolves_even_if_unresolvable() {
        let registries = RegistryCache::new();
        let component = ResolvableComponent::HolderReference {
            component: "minecraft:chicken/variant".to_string(),
            registry: "minecraft:chicken_variant".to_string(),
            reference: "minecraft:temperate".to_string(),
        };

        let (key, value) = component.resolve(&registries).expect("always resolves");
        assert_eq!(key, "minecraft:chicken/variant");
        assert_eq!(value, ResolvedComponentValue::HolderReference(-1));
    }

    #[test]
    fn test_holder_set_resolves_each_reference() {
        let mut cache = RegistryCache::new();
        cache.load_jukebox_songs(vec![
            (
                "minecraft:cat".to_string(),
                0,
                JukeboxSong {
                    id: String::new(),
                    registry_id: 0,
                    sound_event: String::new(),
                    description: String::new(),
                },
            ),
            (
                "minecraft:13".to_string(),
                1,
                JukeboxSong {
                    id: String::new(),
                    registry_id: 0,
                    sound_event: String::new(),
                    description: String::new(),
                },
            ),
        ]);

        let component = ResolvableComponent::HolderSet {
            component: "minecraft:jukebox_playable".to_string(),
            registry: Some("minecraft:jukebox_song".to_string()),
            references: vec!["minecraft:cat".to_string(), "minecraft:13".to_string()],
        };

        let (_, value) = component.resolve(&cache).expect("always resolves");
        assert_eq!(value, ResolvedComponentValue::HolderSet(vec![0, 1]));
    }

    /// Matches `ResolvableHolderSetComponent.resolve()`'s `registry.map(...).orElse(EMPTY)`.
    #[test]
    fn test_holder_set_empty_when_no_registry() {
        let registries = RegistryCache::new();
        let component = ResolvableComponent::HolderSet {
            component: "minecraft:some_set".to_string(),
            registry: None,
            references: vec!["minecraft:whatever".to_string()],
        };

        let (_, value) = component.resolve(&registries).expect("always resolves");
        assert_eq!(value, ResolvedComponentValue::HolderSet(Vec::new()));
    }

    #[test]
    fn test_damage_type_holder_reference_resolves() {
        let mut cache = RegistryCache::new();
        cache.load_damage_types(vec![(
            "minecraft:spear".to_string(),
            3,
            DamageType {
                id: String::new(),
                registry_id: 0,
                message_id: String::new(),
                scaling: String::new(),
                exhaustion: 0.0,
                effects: String::new(),
            },
        )]);

        let component = ResolvableComponent::HolderReference {
            component: "minecraft:damage_type".to_string(),
            registry: "minecraft:damage_type".to_string(),
            reference: "minecraft:spear".to_string(),
        };

        let (_, value) = component.resolve(&cache).expect("always resolves");
        assert_eq!(value, ResolvedComponentValue::HolderReference(3));
    }
}
