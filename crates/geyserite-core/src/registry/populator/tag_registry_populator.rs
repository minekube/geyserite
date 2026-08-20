//! Tag registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//!
//! This populator loads Bedrock item tags from `bedrock/item_tags.{version}.json` files and
//! maps them to Java item IDs for recipe/crafting compatibility.
//!
//! ## Purpose
//!
//! Bedrock uses tags (like `minecraft:planks`) in recipes and UI to group items. This populator
//! creates a reverse mapping from Java item ID sets to Bedrock tag names, allowing
//! `inventory::recipe_util::translate_to_input` to substitute a single compact Bedrock
//! `ItemTagDescriptor` for a recipe ingredient position, instead of listing every concrete item
//! individually, whenever the position's resolved Java items exactly match a known Bedrock tag.
//!
//! ## Single supported palette version
//!
//! Java iterates three Bedrock palette versions (`1_21_130`/v898, `1_26_0`/v924, `1_26_10`/v944)
//! and loads `item_tags.{version}.json` for each, matching `Registries.ITEMS`'s equivalent
//! multi-version support. This port only maintains a single, unversioned item mapping table
//! (see `registry::populator::item::populate_item_mappings`'s own doc comment: "This port
//! simplifies that to a single unified table ... used for every session regardless of negotiated
//! Bedrock protocol version"), keyed to `DEFAULT_BEDROCK_PROTOCOL` (924, i.e. `1_26_0` - the same
//! version `ItemRegistries`/`BlockRegistries` already use as their sole supported version, see
//! `registry::populator::block`'s `palette_versions` single-entry precedent). This populator
//! follows the same simplification: it only loads `item_tags.1_26_0.json`, registered under
//! `DEFAULT_BEDROCK_PROTOCOL`. Widening to multiple palette versions would require first widening
//! `ItemRegistries`/`BlockRegistries` to genuinely support multiple simultaneous item/block
//! tables - a much larger, pre-existing architectural gap that's out of scope here (see the same
//! note in `item.rs`).
//!
//! ## What this enables
//!
//! `Registries::tags()` (`Registries.TAGS` in Java) has exactly one consumer in upstream Geyser:
//! `RecipeUtil.lookupBedrockTag()`, ported to `inventory::recipe_util::lookup_bedrock_tag`. See
//! that file's module doc comment for how the `SlotDisplay::Composite`/`SlotDisplay::Tag`
//! branches use it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::registry::{DEFAULT_BEDROCK_PROTOCOL, ItemRegistries, Registries};

/// Populates tag registries for item tag lookups
///
/// Tags are used in Bedrock for grouping items in recipes and UI.
/// This populator creates mappings from Java item ID sets to their
/// corresponding Bedrock tag names.
pub struct TagRegistryPopulator;

impl TagRegistryPopulator {
    /// Populates the tag registry for all supported protocol versions.
    ///
    /// Ported from `TagRegistryPopulator.populate()`. Requires item mappings to already be
    /// loaded (`ItemRegistries::load()`, called from `Registries::load()`, which always runs
    /// before `Registries::populate()` calls this) - if they aren't, this logs a warning and
    /// leaves the tag registry empty rather than panicking, matching this port's general
    /// "degrade, don't crash" pattern for populate-time ordering issues.
    pub fn populate() {
        let Some(mappings) = ItemRegistries::get_populated_mappings() else {
            tracing::warn!(
                "TagRegistryPopulator: item mappings not loaded yet, skipping Bedrock tag population"
            );
            return;
        };

        // See module doc "Single supported palette version": Java iterates
        // `[("1_21_130", v898), ("1_26_0", v924), ("1_26_10", v944)]`; this port only has a
        // single item mapping table, for `DEFAULT_BEDROCK_PROTOCOL` (924 / "1_26_0").
        let version_str = "1_26_0";
        let protocol_version = DEFAULT_BEDROCK_PROTOCOL;

        let json = include_str!("../../../../../resources/bedrock/item_tags.1_26_0.json");
        let bedrock_tags: HashMap<String, Vec<String>> = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("Failed to parse item_tags.{version_str}.json: {e}");
                return;
            }
        };

        let mut java_items_to_bedrock_tag: HashMap<Vec<i32>, String> = HashMap::new();

        for (tag_name, bedrock_identifiers) in bedrock_tags {
            if bedrock_identifiers.len() <= 1 {
                // For our usecase, we don't need this. Empty values are worthless; one value
                // can just be a reference to the item itself, instead of the tag.
                continue;
            }

            let mut java_ids: Vec<i32> = Vec::with_capacity(bedrock_identifiers.len());
            for bedrock_identifier in &bedrock_identifiers {
                // Fast path: `Registries.JAVA_ITEM_IDENTIFIERS.get(bedrockIdentifier)` - most
                // Bedrock identifiers coincide with their Java identifier.
                let java_id = mappings
                    .get_by_identifier(bedrock_identifier)
                    .map(|mapping| mapping.java_id)
                    .or_else(|| {
                        // "Time to search the long way around" - scan every mapping for one
                        // whose *Bedrock* identifier (not Java identifier) matches.
                        mappings
                            .iter()
                            .find(|mapping| &mapping.bedrock_identifier == bedrock_identifier)
                            .map(|mapping| mapping.java_id)
                    });

                let Some(java_id) = java_id else {
                    // Triggers for Bedrock-only spawn eggs. We don't care.
                    continue;
                };

                java_ids.push(java_id);
            }

            // Sort IDs so equality checks just have to match if each is equal and not
            // necessarily an order difference.
            java_ids.sort_unstable();

            java_items_to_bedrock_tag.insert(java_ids, tag_name);
        }

        tracing::info!(
            "Loaded {} Bedrock item tags for protocol version {protocol_version}",
            java_items_to_bedrock_tag.len()
        );
        Registries::tags().register(protocol_version, Arc::new(java_items_to_bedrock_tag));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Populating the tag registry requires item mappings to already be loaded - this exercises
    /// the real resource file (`resources/bedrock/item_tags.1_26_0.json`) end to end and checks
    /// a couple of well-known multi-item tags resolve to the expected sorted Java item ID sets.
    #[test]
    fn test_populate_loads_known_tags() {
        ItemRegistries::load();
        TagRegistryPopulator::populate();

        let tags = Registries::tags()
            .get(DEFAULT_BEDROCK_PROTOCOL)
            .expect("tag registry should be populated for the default protocol version");
        assert!(!tags.is_empty());

        let mappings = ItemRegistries::get_populated_mappings().expect("item mappings loaded");

        // `minecraft:planks` should contain every plank-type Java item, sorted by Java ID.
        let mut expected_planks: Vec<i32> = mappings
            .iter()
            .filter(|m| m.java_identifier.ends_with("_planks"))
            .map(|m| m.java_id)
            .collect();
        expected_planks.sort_unstable();
        assert!(!expected_planks.is_empty(), "test setup: expected at least one *_planks item");

        let planks_tag_name = tags.get(&expected_planks);
        assert_eq!(
            planks_tag_name.map(String::as_str),
            Some("minecraft:planks"),
            "expected {expected_planks:?} to resolve to minecraft:planks, tags contents: {tags:?}"
        );
    }

    /// Every entry the populator inserts must satisfy the invariants it establishes: sorted,
    /// non-empty, more than one item (single/empty-value tag entries are skipped entirely).
    #[test]
    fn test_populate_invariants() {
        ItemRegistries::load();
        TagRegistryPopulator::populate();

        let tags = Registries::tags()
            .get(DEFAULT_BEDROCK_PROTOCOL)
            .expect("tag registry should be populated");

        for (java_ids, tag_name) in tags.iter() {
            assert!(java_ids.len() > 1, "tag {tag_name:?} unexpectedly has <= 1 item: {java_ids:?}");
            assert!(
                java_ids.windows(2).all(|w| w[0] <= w[1]),
                "tag {tag_name:?}'s Java IDs must be sorted: {java_ids:?}"
            );
        }
    }
}
