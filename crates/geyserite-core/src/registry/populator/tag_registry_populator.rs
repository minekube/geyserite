//! Tag registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//!
//! Bedrock uses tags (like `minecraft:planks`) in recipes. If the items that fit into a slot of a recipe
//! are exactly the ones of a tag, the client gets the tag instead of every single item.
//!
//! The tags are the same for every Bedrock version, but the items are not. `tables/tags.bin` has them by the
//! Java items, a test makes it from `bedrock/item_tags.26_30.json`, the newest ones that Geyser has.

use crate::registry::ItemRegistries;
use crate::tables::Parts;

/// For each version in the order of [`PALETTES`](super::PALETTES) two lists: the Java IDs of the items as
/// [`key`] makes them, sorted, and the tags that belong to them
static TABLE: Parts = Parts::new(include_bytes!("../../../tables/tags.bin"));

pub struct TagRegistryPopulator;

impl TagRegistryPopulator {
    /// The tag that has exactly these Java items, which have to be sorted
    ///
    /// Ported from: `Registries.TAGS`
    pub fn tag_of(protocol_version: i32, items: &[i32]) -> Option<&'static str> {
        let version = TABLE.parts(ItemRegistries::version(protocol_version));
        let tag = version.parts(0).find(key(items)?)?;
        Some(version.parts(1).text(tag))
    }
}

fn key(items: &[i32]) -> Option<Vec<u8>> {
    let mut key = Vec::with_capacity(2 * items.len());
    for item in items {
        key.extend(u16::try_from(*item).ok()?.to_le_bytes());
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use indexmap::IndexMap;

    use super::super::{read_resource, PALETTES};
    use super::*;
    use crate::tables::making;

    /// The tags of a version by the Java items, as the program read them at its start before there was a
    /// table
    ///
    /// Ported from: `TagRegistryPopulator.populate`
    fn read_tags(protocol_version: i32) -> BTreeMap<Vec<i32>, String> {
        let mappings = ItemRegistries::vanilla(protocol_version);
        let json = read_resource("resources/bedrock/item_tags.26_30.json").unwrap();
        // In the order of the file, as the last one counts if two tags have the same items
        let bedrock_tags: IndexMap<String, Vec<String>> = serde_json::from_slice(&json).unwrap();

        let mut tags = BTreeMap::new();
        for (tag, bedrock_identifiers) in bedrock_tags {
            // For our usecase, we don't need this. Empty values are worthless; one value can just be a
            // reference to the item itself, instead of the tag.
            if bedrock_identifiers.len() <= 1 {
                continue;
            }
            let java_id = |identifier: &String| {
                // Most of them have the same name in both games
                let mapping = mappings.get_by_identifier(identifier);
                // Time to search the long way around
                mapping.or_else(|| mappings.iter().find(|mapping| mapping.bedrock_identifier == identifier))
            };
            // Bedrock has spawn eggs that Java doesn't have. We don't care.
            let items = bedrock_identifiers.iter().filter_map(java_id);
            let mut items: Vec<i32> = items.map(|mapping| mapping.java_id).collect();
            items.sort_unstable();
            tags.insert(items, tag);
        }
        tags
    }

    #[test]
    fn tags_table_fits() {
        let versions = PALETTES.map(|(_, protocol_version)| {
            let tags = read_tags(protocol_version);
            let tags: BTreeMap<_, _> = tags.into_iter().map(|(items, tag)| (key(&items).unwrap(), tag)).collect();
            making::parts([making::sorted_parts(tags.keys()), making::parts(tags.values())])
        });
        making::check("tags.bin", include_bytes!("../../../tables/tags.bin"), &making::parts(versions));
    }

    #[test]
    fn every_version_has_the_tags_of_the_file() {
        for (palette, protocol_version) in PALETTES {
            let tags = read_tags(protocol_version);
            assert!(!tags.is_empty(), "{palette}");
            for (items, tag) in &tags {
                assert_eq!(TagRegistryPopulator::tag_of(protocol_version, items), Some(tag.as_str()), "{palette}");
                let mut fewer = items.clone();
                fewer.pop();
                let expected = tags.get(&fewer).map(String::as_str);
                assert_eq!(TagRegistryPopulator::tag_of(protocol_version, &fewer), expected, "{palette}");
            }
        }
    }

    #[test]
    fn the_last_tag_with_the_same_items_counts() {
        let tags = read_tags(2169);
        let has = |name: &str| tags.values().any(|tag| tag == name);
        assert!(has("minecraft:wool") && !has("minecraft:sulfur_cube_archetype_light"));
        assert!(has("minecraft:stone_tool_materials") && !has("minecraft:stone_crafting_materials"));
    }

    #[test]
    fn planks_are_a_tag() {
        for (palette, protocol_version) in PALETTES {
            let mappings = ItemRegistries::vanilla(protocol_version);
            // Poplar is newer than the tags of Bedrock that we have
            let planks = mappings.iter().filter(|mapping| mapping.java_identifier.ends_with("_planks"));
            let planks = planks.filter(|mapping| mapping.java_identifier != "minecraft:poplar_planks");
            let planks: Vec<i32> = planks.map(|mapping| mapping.java_id).collect();
            let tag_of = |items: &[i32]| TagRegistryPopulator::tag_of(protocol_version, items);
            assert_eq!(tag_of(&planks), Some("minecraft:planks"), "{palette}");
            for unknown in [&[][..], &[-1, 1], &[i32::MAX - 1, i32::MAX], &planks[1..]] {
                assert_eq!(tag_of(unknown), None, "{palette} {unknown:?}");
            }
        }
    }

    #[test]
    fn test_26_2_game_data_assets_include_sulfur_content() {
        let entity_identifiers = crate::resources::read("bedrock/entity_identifiers.dat").unwrap();
        assert!(
            entity_identifiers
                .windows(b"minecraft:sulfur_cube".len())
                .any(|window| window == b"minecraft:sulfur_cube"),
            "26.2 entity identifiers must advertise minecraft:sulfur_cube"
        );

        let biomes: serde_json::Value = serde_json::from_str(&crate::resources::text(
            "bedrock/stripped_biome_definitions.json",
        ))
        .expect("26.2 biome definitions should be valid JSON");
        assert!(
            biomes.get("minecraft:sulfur_caves").is_some(),
            "26.2 biome definitions must include minecraft:sulfur_caves"
        );
    }
}
