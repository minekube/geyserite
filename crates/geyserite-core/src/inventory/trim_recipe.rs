//! Trim material/pattern registry entry readers (armor trim smithing recipe support).
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/TrimRecipe.java (renamed to
//! `TrimRecipes.java` by upstream commit range `689f4d7df..fac896ef3`; see below).
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/TrimRecipes.java
//!
//! Only `readTrimMaterial`/`readTrimPattern` (the `RegistryEntryContext`-based readers Java
//! registers for `JavaRegistries.TRIM_MATERIAL`/`TRIM_PATTERN`) are ported here - the
//! `ID`/`BASE`/`ADDITION`/`TEMPLATE` `CraftingDataPacket` constants from the same Java file are
//! already inlined directly at their one use site
//! (`translator::protocol::java::update_recipes::send_trim_data_packet`), matching this port's
//! existing convention there.
//!
//! # Known drift: functions here match the pre-rename `TrimRecipe.readTrimMaterial`/
//! `readTrimPattern` signatures, not the current upstream split
//!
//! At `fac896ef3` Geyser split this file's per-entry readers in two: `readTrimMaterial`/
//! `readTrimPattern` now just parse raw `ArmorTrim.TrimMaterial`/`ArmorTrim.TrimPattern` Java data
//! (no session, no Bedrock translation), and a new `initializeBedrockTrimRecipes(GeyserSession)`
//! method - called once item mappings are session-final - does the Bedrock `TrimMaterial`/
//! `TrimPattern` translation this file's `read_trim_material`/`read_trim_pattern` still do inline
//! at registry-parse time. Upstream made this change so translation runs after custom-item-aware
//! item mappings are ready, rather than during early registry-data parsing.
//!
//! This port keeps the old inline-translation shape deliberately for now: the only behavior the
//! split would change here is [`material_providers`]'s matching loop, and that function already
//! always returns an empty `Vec` (a separately tracked, real gap - the Java item-default-
//! components subsystem this depends on isn't ported yet; see its doc comment). `read_trim_pattern`'s
//! item lookup uses only vanilla item mappings, which this port populates at startup rather than
//! per-session, so it isn't affected by the parse-timing concern that motivated the split either.
//! Adopting the new two-step shape should happen together with porting the item-default-
//! components subsystem, not before - doing it now would restructure session lifecycle code for
//! zero observable behavior change.

use geyserite_api::util::Identifier;

use crate::session::cache::registry::RegistryEntryContext;
use crate::text::chat_color;
use crate::translator::text::color_to_code;

/// Resolved Bedrock trim material data (`org.cloudburstmc.protocol.bedrock.data.TrimMaterial`'s
/// three constructor fields).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTrimMaterial {
    pub material_id: String,
    pub color: String,
    pub item_name: String,
}

/// Resolved Bedrock trim pattern data (`org.cloudburstmc.protocol.bedrock.data.TrimPattern`'s
/// two constructor fields).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTrimPattern {
    pub pattern_id: String,
    pub item_name: String,
}

/// Strip the default `minecraft` namespace from an identifier, matching Java's
/// `Key.asMinimalString()` (used throughout `RegistryEntryContext::id()` callers in this repo -
/// see `RegistryCache`'s existing `TrimMaterial`/`TrimPattern` doc comments).
///
/// `pub(crate)` (rather than private) so `RegistryCache::resolvable_network_id` can reuse it when
/// looking up `minecraft:trim_material`/`minecraft:trim_pattern` references from
/// `resolvable_item_data_components.json` - those registries are the only ones this port stores
/// keyed by minimal string rather than full key, so the lookup needs the same normalization this
/// module already applies when populating them.
pub(crate) fn as_minimal_string(id: &str) -> String {
    match Identifier::parse(id) {
        Ok(identifier) if identifier.is_vanilla() => identifier.path().to_string(),
        Ok(identifier) => identifier.as_string(),
        Err(_) => id.to_string(),
    }
}

/// Read a `minecraft:trim_material` registry entry into Bedrock `TrimMaterial` data.
///
/// Ported from: `TrimRecipe.readTrimMaterial(RegistryEntryContext)`.
///
/// - `color`: derived from the entry's `description` text component's root style color (find
///   the nearest legacy color to whatever color the Java description uses to render, matching
///   the color players see when hovering the item in Java Edition). Java computes this by
///   serializing `Component.space().style(description.style())` through its full
///   `MessageTranslator.convertMessage` legacy-serialization pipeline and slicing out the
///   resulting 2-character `§<code>` substring; that pipeline always reduces to exactly that
///   (a single "§" + color-letter pair, or nothing if the style has no color) for a
///   single-space, no-nested-children input with only a color set (verified by hand - see the
///   reasoning trail in this port's commit history) - the two-line color extraction below reads
///   the description's `color` field directly and maps it through the same
///   [`color_to_code`]/palette logic `convert_message` already uses, which is
///   functionally identical without re-implementing generic component-serialization machinery.
///   Falls back to [`chat_color::WHITE`] when no color is present, matching Java's
///   `legacy.isBlank() ? ChatColor.WHITE : ...` branch.
/// - `item_name`: the Bedrock identifier of the Java item that "provides" this trim material
///   (e.g. `minecraft:iron_ingot` for the `iron` material), resolved via [`material_providers`].
///   Falls back to [`crate::registry::r#type::ItemMapping::air`]'s identifier when no provider
///   is found, matching Java's own `trimItem == null -> ItemMapping.AIR` handling (upstream
///   commit 19798b238) - an expected outcome for materials with no matching item, not just a
///   missing-data fallback.
pub fn read_trim_material(context: &RegistryEntryContext) -> ResolvedTrimMaterial {
    let key = as_minimal_string(context.id());
    let color = trim_description_color(context.data());

    // `int networkId = context.getNetworkId(context.id());` - only meaningful once
    // `material_providers()` returns real entries (see its doc comment); computed here anyway
    // for exact structural fidelity with Java, so this starts working with zero further changes
    // once that data exists.
    let network_id = Identifier::parse(context.id())
        .map(|id| context.get_network_id(&id))
        .unwrap_or(-1);

    let mut item_name: Option<String> = None;
    if let Some(session) = context.session() {
        for provider in material_providers(&session.component_cache().read()) {
            let matches = match &provider.holder {
                TrimMaterialProviderHolder::Custom { asset_base } => asset_base == context.id(),
                TrimMaterialProviderHolder::RegistryId(id) => *id == network_id,
            };
            if matches {
                item_name = session
                    .item_mappings()
                    .get_by_identifier(&provider.java_item_identifier)
                    .map(|mapping| mapping.bedrock_identifier.clone());
                break;
            }
        }
    }
    let item_name = item_name.unwrap_or_else(|| crate::registry::r#type::ItemMapping::air().bedrock_identifier.clone());

    ResolvedTrimMaterial {
        material_id: key,
        color,
        item_name,
    }
}

/// Read a `minecraft:trim_pattern` registry entry into Bedrock `TrimPattern` data.
///
/// Ported from: `TrimRecipe.readTrimPattern(RegistryEntryContext)`. Reads nothing from
/// `context.data()` at all (unlike `read_trim_material`) - the Bedrock template-item identifier
/// is derived purely from `context.id()` plus an `ItemMapping` lookup for
/// `"<id>_armor_trim_smithing_template"`.
pub fn read_trim_pattern(context: &RegistryEntryContext) -> ResolvedTrimPattern {
    let key = as_minimal_string(context.id());
    let identifier = format!("{}_armor_trim_smithing_template", context.id());

    let item_name = context
        .session()
        .and_then(|session| session.item_mappings().get_by_identifier(&identifier))
        .map(|mapping| mapping.bedrock_identifier.clone())
        .unwrap_or_else(|| crate::registry::r#type::ItemMapping::air().bedrock_identifier.clone());

    ResolvedTrimPattern {
        pattern_id: key,
        item_name,
    }
}

/// Extract a Bedrock legacy color code from a `minecraft:trim_material` registry entry's
/// `description` field - see [`read_trim_material`]'s doc comment for the derivation.
fn trim_description_color(data: &nbtx::Value) -> String {
    let description = match data {
        nbtx::Value::Compound(map) => map.get("description"),
        _ => None,
    };
    let color_name = match description {
        Some(nbtx::Value::Compound(desc)) => match desc.get("color") {
            Some(nbtx::Value::String(color)) => Some(color.as_str()),
            _ => None,
        },
        _ => None,
    };

    color_name
        .and_then(color_to_code)
        .map(|code| format!("{}{}", chat_color::ESCAPE, code))
        .unwrap_or_else(|| chat_color::WHITE.to_string())
}

/// A `Holder<ArmorTrim.TrimMaterial>` key of the `materialProviders()` map - see its own doc
/// comment. Mirrors [`geyserite_protocol_java::data::TrimMaterialHolder`]'s two variants, but
/// only carries the one field each branch of `read_trim_material`'s matching logic needs
/// (`assetBase`/registry id), rather than the full inline `TrimMaterial` payload.
enum TrimMaterialProviderHolder {
    RegistryId(i32),
    Custom { asset_base: String },
}

/// One entry of `materialProviders()`'s map: a provider holder, paired with the Java item
/// identifier whose `PROVIDES_TRIM_MATERIAL` default component held it.
struct TrimMaterialProvider {
    holder: TrimMaterialProviderHolder,
    java_item_identifier: String,
}

/// Ported from: `TrimRecipe.materialProviders()` - builds a `Map<Holder<ArmorTrim.TrimMaterial>,
/// Item>` by scanning every registered Java item's `PROVIDES_TRIM_MATERIAL` *default* (base, not
/// per-stack-patched) data component.
///
/// The item-default-components store this needs
/// (`crate::registry::populator::data_component_registry_populator::default_components_for_item`,
/// backed by `resources/mappings/item_data_components.json`) was assessed as a real, substantial,
/// separately-scoped task when this function was first written - and has since been ported (for
/// an unrelated change), closing that gap. This function was previously a stub that always
/// returned an empty list; wired up for real now that its prerequisite exists.
///
/// Unlike Java (which builds this map once in `initializeBedrockTrimRecipes` and reuses it for
/// every material), this port rebuilds it on every call since `read_trim_material` is invoked
/// per registry entry rather than once per connection - an O(items) scan repeated a handful of
/// times at configuration time, not a hot path.
///
/// Takes `&ComponentCache` rather than `&GeyserSession` so it's directly testable without a live
/// session, matching the same pattern `GeyserItemStack::get_component`'s own tests use.
fn material_providers(component_cache: &crate::session::cache::ComponentCache) -> Vec<TrimMaterialProvider> {
    use crate::inventory::item_stack::GeyserItemStack;
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, TrimMaterialHolder};

    // `crate::item::items::all_items()` only returns items whose `Lazy` static has already
    // been dereferenced somewhere; unlike Java's eagerly-populated `Registries.JAVA_ITEMS`,
    // nothing else in this port forces every item constant to register. `ITEMS` exists
    // specifically to force that (touches every item constant in its initializer) - force it
    // here so this scan is actually complete, matching Java's guarantee.
    once_cell::sync::Lazy::force(&crate::item::items::ITEMS);

    let mut providers = Vec::new();
    for item in crate::item::items::all_items() {
        let Some(java_id) = item.java_id() else { continue };
        let identifier = &item.java_identifier;
        let stack = GeyserItemStack::new(java_id, 1);
        if let Some(DataComponentValue::ProvidesTrimMaterial(holder)) = stack.get_component(
            identifier,
            component_cache,
            DataComponentType::ProvidesTrimMaterial,
        ) {
            let holder = match holder {
                TrimMaterialHolder::RegistryId(id) => TrimMaterialProviderHolder::RegistryId(id),
                TrimMaterialHolder::Custom(material) => {
                    TrimMaterialProviderHolder::Custom { asset_base: material.asset_base }
                }
            };
            providers.push(TrimMaterialProvider {
                holder,
                java_item_identifier: identifier.clone(),
            });
        }
    }
    providers
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::packets::clientbound::RegistryEntry;
    use std::collections::HashMap;

    fn material_entry(id: &str, color: Option<&str>) -> RegistryEntry {
        let mut description = HashMap::new();
        if let Some(color) = color {
            description.insert("color".to_string(), nbtx::Value::String(color.to_string()));
        }
        let mut compound = HashMap::new();
        compound.insert("description".to_string(), nbtx::Value::Compound(description));
        RegistryEntry {
            id: id.to_string(),
            data: Some(nbtx::Value::Compound(compound)),
        }
    }

    #[test]
    fn test_read_trim_material_color_from_description() {
        let entry = material_entry("minecraft:iron", Some("gray"));
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        let material = read_trim_material(&context);
        assert_eq!(material.material_id, "iron"); // minimal string - "minecraft:" stripped
        assert_eq!(material.color, "\u{00A7}7"); // gray -> §7
        // No session in this context -> material_providers() is never consulted -> falls back
        // to AIR's identifier (real provider resolution is covered by
        // material_providers_finds_redstones_registered_provider below).
        assert_eq!(material.item_name, "minecraft:air");
    }

    #[test]
    fn test_read_trim_material_no_color_falls_back_to_white() {
        let entry = material_entry("minecraft:custom", None);
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        let material = read_trim_material(&context);
        assert_eq!(material.color, chat_color::WHITE);
    }

    #[test]
    fn test_read_trim_material_non_vanilla_namespace_keeps_full_key() {
        let entry = material_entry("civilization:frost", Some("aqua"));
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        let material = read_trim_material(&context);
        assert_eq!(material.material_id, "civilization:frost");
        assert_eq!(material.color, "\u{00A7}b"); // aqua -> §b
    }

    #[test]
    fn test_read_trim_pattern_key_without_session_falls_back_to_air() {
        let entry = RegistryEntry {
            id: "minecraft:coast".to_string(),
            data: None,
        };
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        let pattern = read_trim_pattern(&context);
        assert_eq!(pattern.pattern_id, "coast");
        assert_eq!(pattern.item_name, "minecraft:air");
    }

    /// A null (missing) `description` NBT field is a real wire condition, and must not panic.
    #[test]
    fn test_read_trim_material_null_data_falls_back() {
        let entry = RegistryEntry {
            id: "minecraft:diamond".to_string(),
            data: None,
        };
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        let material = read_trim_material(&context);
        assert_eq!(material.material_id, "diamond");
        assert_eq!(material.color, chat_color::WHITE);
        assert_eq!(material.item_name, "minecraft:air");
    }

    /// Proves `material_providers()` now finds real entries from the item-default-components
    /// store (previously always returned an empty `Vec` pending that store's port). Uses the
    /// exact same setup as `item_stack::tests::
    /// test_gather_components_merges_resource_defaults_resolved_values_and_patch_removals`,
    /// which already establishes that `minecraft:redstone` (Java id 745) has a real
    /// `PROVIDES_TRIM_MATERIAL` default component resolving to registry id 7.
    #[test]
    fn material_providers_finds_redstones_registered_provider() {
        use crate::registry::populator::DataComponentRegistryPopulator;
        use crate::session::cache::registry::JavaRegistries;
        use crate::session::cache::registry_cache::TrimMaterial;
        use crate::session::cache::{ComponentCache, RegistryCache};

        DataComponentRegistryPopulator::populate();
        DataComponentRegistryPopulator::load_resolvable_components();

        let mut registries =
            RegistryCache::with_key(JavaRegistries::TRIM_MATERIAL, "minecraft:redstone", 7);
        registries.load_trim_materials(vec![(
            "redstone".to_string(),
            7,
            TrimMaterial {
                id: String::new(),
                registry_id: 7,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);

        let providers = material_providers(&cache);
        let redstone = providers
            .iter()
            .find(|p| p.java_item_identifier == "minecraft:redstone")
            .expect("minecraft:redstone must be found as a trim material provider");
        assert!(matches!(redstone.holder, TrimMaterialProviderHolder::RegistryId(7)));
    }
}
