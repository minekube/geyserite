//! Potion mix registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/PotionMixRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/PotionMixRegistryLoader.java

use bedrock_protocol_rs::packet::PotionMixData;

use crate::inventory::Potion;
use crate::item::items;
use crate::item::types::Item;
use crate::registry::{ItemMapping, ItemRegistries};
use crate::translator::item::ItemMappings;

/// Generates a collection of `PotionMixData` that enables the
/// Bedrock client to place brewing items into the brewing stand.
/// (Does not contain actual potion mixes.)
///
/// Designed to replicate Java Edition behavior.
/// (Ex: Bedrock cannot normally place glass bottles or fully upgraded
/// potions into the brewing stand, but Java can.)
pub struct PotionMixRegistryLoader;

impl PotionMixRegistryLoader {
    /// Build potion-mix placement data for one negotiated Bedrock protocol palette.
    pub fn load_for_protocol(protocol_version: i32) -> Vec<PotionMixData> {
        match ItemRegistries::get_mappings(protocol_version) {
            Some(mappings) => Self::build(&mappings),
            None => {
                tracing::warn!(
                    "PotionMixRegistryLoader::load_for_protocol({protocol_version}) called before \
                     that item palette was populated; brewing stand potion mixing will not work \
                     for this Bedrock session."
                );
                Vec::new()
            }
        }
    }

    /// Loads potion mix data from the default populated item mappings.
    ///
    /// Kept for non-session callers and focused loader tests. Live session translation uses
    /// [`Self::load_for_protocol`] so every supported codec receives identifiers from its own
    /// versioned item palette.
    pub fn load() -> Vec<PotionMixData> {
        match ItemRegistries::get_populated_mappings() {
            Some(mappings) => Self::build(mappings),
            None => {
                tracing::warn!(
                    "PotionMixRegistryLoader::load() called before item mappings were populated; \
                     brewing stand potion mixing will not work for Bedrock players this session."
                );
                Vec::new()
            }
        }
    }

    fn build(mappings: &ItemMappings) -> Vec<PotionMixData> {
        let ingredients: Vec<&ItemMapping> = [
            &*items::NETHER_WART,
            &*items::REDSTONE,
            &*items::GLOWSTONE_DUST,
            &*items::FERMENTED_SPIDER_EYE,
            &*items::GUNPOWDER,
            &*items::DRAGON_BREATH,
            &*items::SUGAR,
            &*items::RABBIT_FOOT,
            &*items::GLISTERING_MELON_SLICE,
            &*items::SPIDER_EYE,
            &*items::PUFFERFISH,
            &*items::MAGMA_CREAM,
            &*items::GOLDEN_CARROT,
            &*items::BLAZE_POWDER,
            &*items::GHAST_TEAR,
            &*items::TURTLE_HELMET,
            &*items::PHANTOM_MEMBRANE,
            // 1.21
            &*items::STONE,
            &*items::SLIME_BLOCK,
            &*items::COBWEB,
            &*items::BREEZE_ROD,
        ]
        .into_iter()
        .map(|item| Self::get_non_null(mappings, item))
        .collect();

        let inputs: [&ItemMapping; 3] = [
            Self::get_non_null(mappings, &items::POTION),
            Self::get_non_null(mappings, &items::SPLASH_POTION),
            Self::get_non_null(mappings, &items::LINGERING_POTION),
        ];

        let glass_bottle = Self::get_non_null(mappings, &items::GLASS_BOTTLE);

        let mut potion_mixes = Vec::new();

        // Add all types of potions as inputs
        let filler_ingredient = ingredients[0];
        for entry_input in &inputs {
            for potion in Potion::VALUES {
                potion_mixes.push(PotionMixData {
                    input_id: entry_input.bedrock_runtime_id,
                    input_meta: potion.bedrock_id() as i32,
                    reagent_id: filler_ingredient.bedrock_runtime_id,
                    reagent_meta: filler_ingredient.bedrock_data,
                    output_id: glass_bottle.bedrock_runtime_id,
                    output_meta: glass_bottle.bedrock_data,
                });
            }
        }

        // Add all brewing ingredients
        // Also adds glass bottle as input
        for ingredient in &ingredients {
            potion_mixes.push(PotionMixData {
                input_id: glass_bottle.bedrock_runtime_id,
                input_meta: glass_bottle.bedrock_data,
                reagent_id: ingredient.bedrock_runtime_id,
                reagent_meta: ingredient.bedrock_data,
                output_id: glass_bottle.bedrock_runtime_id,
                output_meta: glass_bottle.bedrock_data,
            });
        }

        potion_mixes
    }

    /// Gets a non-null item mapping, panicking if not found.
    ///
    /// Matches Java's `getNonNull()`, which throws an uncaught `NullPointerException` for the
    /// same condition - this is a "must never happen" invariant (every item referenced above is
    /// a vanilla item that must exist in `items.json`), not a recoverable runtime error.
    fn get_non_null<'a>(mappings: &'a ItemMappings, java_item: &Item) -> &'a ItemMapping {
        mappings
            .get_by_identifier(&java_item.java_identifier)
            .unwrap_or_else(|| {
                panic!(
                    "No item entry exists for java identifier: {}",
                    java_item.java_identifier
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Potion;

    /// All Java identifiers `PotionMixRegistryLoader::build()` looks up, in the same order
    /// used to compute the expected count below (21 brewing ingredients + potion/splash/
    /// lingering potion inputs + glass bottle).
    const REQUIRED_IDENTIFIERS: &[&str] = &[
        "minecraft:nether_wart",
        "minecraft:redstone",
        "minecraft:glowstone_dust",
        "minecraft:fermented_spider_eye",
        "minecraft:gunpowder",
        "minecraft:dragon_breath",
        "minecraft:sugar",
        "minecraft:rabbit_foot",
        "minecraft:glistering_melon_slice",
        "minecraft:spider_eye",
        "minecraft:pufferfish",
        "minecraft:magma_cream",
        "minecraft:golden_carrot",
        "minecraft:blaze_powder",
        "minecraft:ghast_tear",
        "minecraft:turtle_helmet",
        "minecraft:phantom_membrane",
        "minecraft:stone",
        "minecraft:slime_block",
        "minecraft:cobweb",
        "minecraft:breeze_rod",
        "minecraft:potion",
        "minecraft:splash_potion",
        "minecraft:lingering_potion",
        "minecraft:glass_bottle",
    ];

    /// Builds a minimal `ItemMappings` with every identifier `build()` needs, giving each a
    /// distinct `bedrock_runtime_id` (index-based) and a distinct non-zero `bedrock_data` so
    /// tests can tell entries apart and confirm both fields flow through.
    fn test_mappings() -> ItemMappings {
        let mut mappings = ItemMappings::new();
        for (i, identifier) in REQUIRED_IDENTIFIERS.iter().enumerate() {
            mappings.add(ItemMapping {
                java_id: i as i32,
                bedrock_runtime_id: 1000 + i as i32,
                bedrock_identifier: identifier.to_string(),
                java_identifier: identifier.to_string(),
                java_only: false,
                is_block: false,
                is_entity_placer: false,
                bedrock_block_runtime_id: None,
                default_block_state_id: 0,
                bedrock_data: 2000 + i as i32,
            });
        }
        mappings
    }

    #[test]
    fn test_build_count_matches_java_formula() {
        // Java: 3 potion-type inputs * Potion.VALUES.length, plus one entry per brewing
        // ingredient (glass bottle + ingredient). `Potion::VALUES` here has 46 entries, matching
        // upstream `Potion.java`'s 46 declared constants (see module doc on
        // `inventory::potion::Potion::VALUES`); 3 inputs and 21 ingredients are the fixed lists
        // ported from `PotionMixRegistryLoader.java`.
        let mappings = test_mappings();
        let potion_mixes = PotionMixRegistryLoader::build(&mappings);

        let expected = 3 * Potion::VALUES.len() + 21;
        assert_eq!(potion_mixes.len(), expected);
    }

    #[test]
    fn test_build_uses_bedrock_runtime_id_and_data_from_mappings() {
        let mappings = test_mappings();
        let potion_mixes = PotionMixRegistryLoader::build(&mappings);

        let nether_wart = mappings.get_by_identifier("minecraft:nether_wart").unwrap();
        let glass_bottle = mappings.get_by_identifier("minecraft:glass_bottle").unwrap();
        let potion = mappings.get_by_identifier("minecraft:potion").unwrap();

        // First entry: minecraft:potion as input, Potion::VALUES[0] as meta, nether_wart (the
        // first ingredient) as reagent, glass_bottle as output.
        let first = &potion_mixes[0];
        assert_eq!(first.input_id, potion.bedrock_runtime_id);
        assert_eq!(first.input_meta, Potion::VALUES[0].bedrock_id() as i32);
        assert_eq!(first.reagent_id, nether_wart.bedrock_runtime_id);
        assert_eq!(first.reagent_meta, nether_wart.bedrock_data);
        assert_eq!(first.output_id, glass_bottle.bedrock_runtime_id);
        assert_eq!(first.output_meta, glass_bottle.bedrock_data);

        // Last entry: glass_bottle -> breeze_rod (final ingredient) -> glass_bottle.
        let breeze_rod = mappings.get_by_identifier("minecraft:breeze_rod").unwrap();
        let last = potion_mixes.last().unwrap();
        assert_eq!(last.input_id, glass_bottle.bedrock_runtime_id);
        assert_eq!(last.input_meta, glass_bottle.bedrock_data);
        assert_eq!(last.reagent_id, breeze_rod.bedrock_runtime_id);
        assert_eq!(last.reagent_meta, breeze_rod.bedrock_data);
        assert_eq!(last.output_id, glass_bottle.bedrock_runtime_id);
        assert_eq!(last.output_meta, glass_bottle.bedrock_data);
    }

    #[test]
    #[should_panic(expected = "No item entry exists for java identifier: minecraft:nether_wart")]
    fn test_build_panics_on_missing_ingredient() {
        // Matches Java's `getNonNull()` throwing an uncaught NullPointerException for the same
        // condition - a missing vanilla item mapping is a "must never happen" invariant.
        let empty = ItemMappings::new();
        PotionMixRegistryLoader::build(&empty);
    }
}
