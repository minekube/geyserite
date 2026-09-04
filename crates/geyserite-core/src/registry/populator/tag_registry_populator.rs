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
//! The tag tables are versioned alongside the block and item palettes. Java 26.2 loads distinct
//! resources for v924, v944, v975, and v1001; recipe translation must therefore select the table
//! for the session's negotiated protocol instead of reusing the v924 table for every client.
//!
//! ## What this enables
//!
//! `Registries::tags()` (`Registries.TAGS` in Java) has exactly one consumer in upstream Geyser:
//! `RecipeUtil.lookupBedrockTag()`, ported to `inventory::recipe_util::lookup_bedrock_tag`. See
//! that file's module doc comment for how the `SlotDisplay::Composite`/`SlotDisplay::Tag`
//! branches use it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::registry::{ItemRegistries, Registries};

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
        const PALETTES: [(i32, &str, &str); 6] = [
            (
                924,
                "26_0",
                include_str!("../../../../../resources/bedrock/item_tags.26_0.json"),
            ),
            (
                944,
                "26_10",
                include_str!("../../../../../resources/bedrock/item_tags.26_10.json"),
            ),
            (
                975,
                "26_20",
                include_str!("../../../../../resources/bedrock/item_tags.26_20.json"),
            ),
            (
                1001,
                "26_30",
                include_str!("../../../../../resources/bedrock/item_tags.26_30.json"),
            ),
            // Ported from: TagRegistryPopulator.populate()'s `paletteVersions` list -
            // protocol 2168 ("26.40") reuses the "26_30" item_tags.json verbatim (no
            // `item_tags.26_40.json` exists upstream; both v1001 and v2168 map to
            // `ObjectIntPair.of("26_30", ...)`).
            (
                2168,
                "26_30",
                include_str!("../../../../../resources/bedrock/item_tags.26_30.json"),
            ),
            // v2169 inherits v2168's codec and current item palette, so it also inherits the
            // upstream 26.30 tags file.
            (
                2169,
                "26_30",
                include_str!("../../../../../resources/bedrock/item_tags.26_30.json"),
            ),
        ];

        for (protocol_version, version_str, json) in PALETTES {
            let Some(mappings) = ItemRegistries::get_mappings(protocol_version) else {
                tracing::warn!(
                    "TagRegistryPopulator: item mappings for protocol v{protocol_version} are not loaded; skipping item_tags.{version_str}.json"
                );
                continue;
            };

            let bedrock_tags: HashMap<String, Vec<String>> = match serde_json::from_str(json) {
                Ok(v) => v,
                Err(e) => {
                    tracing::error!("Failed to parse item_tags.{version_str}.json: {e}");
                    continue;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Populating the tag registry requires item mappings to already be loaded - this exercises
    /// every real 26.2 resource file end to end and checks a well-known multi-item tag resolves
    /// to the expected sorted Java item ID set for each protocol.
    #[test]
    fn test_populate_loads_known_tags() {
        ItemRegistries::load();
        TagRegistryPopulator::populate();

        for protocol in [924, 944, 975, 1001, 2168, 2169] {
            let tags = Registries::tags()
                .get(protocol)
                .unwrap_or_else(|| panic!("tag registry should be populated for v{protocol}"));
            assert!(!tags.is_empty());

            let mappings = ItemRegistries::get_mappings(protocol)
                .unwrap_or_else(|| panic!("item mappings should be populated for v{protocol}"));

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
                "expected {expected_planks:?} to resolve to minecraft:planks for v{protocol}"
            );
        }
    }

    /// Every entry the populator inserts must satisfy the invariants it establishes: sorted,
    /// non-empty, more than one item (single/empty-value tag entries are skipped entirely).
    #[test]
    fn test_populate_invariants() {
        ItemRegistries::load();
        TagRegistryPopulator::populate();

        for protocol in [924, 944, 975, 1001] {
            let tags = Registries::tags()
                .get(protocol)
                .unwrap_or_else(|| panic!("tag registry should be populated for v{protocol}"));

            for (java_ids, tag_name) in tags.iter() {
                assert!(java_ids.len() > 1, "tag {tag_name:?} unexpectedly has <= 1 item: {java_ids:?}");
                assert!(
                    java_ids.windows(2).all(|w| w[0] <= w[1]),
                    "tag {tag_name:?}'s Java IDs must be sorted: {java_ids:?}"
                );
            }
        }
    }

    #[test]
    fn test_26_2_game_data_assets_include_sulfur_content() {
        let entity_identifiers =
            include_bytes!("../../../../../resources/bedrock/entity_identifiers.dat");
        assert!(
            entity_identifiers
                .windows(b"minecraft:sulfur_cube".len())
                .any(|window| window == b"minecraft:sulfur_cube"),
            "26.2 entity identifiers must advertise minecraft:sulfur_cube"
        );

        let biomes: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../resources/bedrock/stripped_biome_definitions.json"
        ))
        .expect("26.2 biome definitions should be valid JSON");
        assert!(
            biomes.get("minecraft:sulfur_caves").is_some(),
            "26.2 biome definitions must include minecraft:sulfur_caves"
        );
    }
}
