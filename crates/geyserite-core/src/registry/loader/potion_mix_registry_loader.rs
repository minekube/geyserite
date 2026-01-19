//! Potion mix registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/PotionMixRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/PotionMixRegistryLoader.java

use crate::item::Item;
use crate::registry::ItemMapping;
use crate::registry::types::ItemMappings;
use std::collections::{HashMap, HashSet};

/// Generates a collection of PotionMixData that enables the
/// Bedrock client to place brewing items into the brewing stand.
/// (Does not contain actual potion mixes.)
///
/// Designed to replicate Java Edition behavior.
/// (Ex: Bedrock cannot normally place glass bottles or fully upgraded
/// potions into the brewing stand, but Java can.)
pub struct PotionMixRegistryLoader;

impl PotionMixRegistryLoader {
    /// Loads potion mix data for all item versions
    ///
    /// # Returns
    /// Map of protocol version to set of potion mix data
    pub fn load() -> HashMap<i32, HashSet<PotionMixData>> {
        // Blocked on: Registries::items().entries() method and full item mapping system
        // The implementation below is ready but requires ItemRegistries to support
        // iterating over version-specific item mappings.
        todo!("Blocked on Registries::items().entries() - need version-specific ItemMappings iteration");

        /* Implementation ready - blocked on ItemMappings and Registries being fully implemented:
        let mut all_potion_mixes = HashMap::new();

        for (version, mappings) in Registries::items().entries() {
            let mut ingredients = Vec::new();
            ingredients.push(Self::get_non_null(mappings, Items::NETHER_WART));
            ingredients.push(Self::get_non_null(mappings, Items::REDSTONE));
            ingredients.push(Self::get_non_null(mappings, Items::GLOWSTONE_DUST));
            ingredients.push(Self::get_non_null(mappings, Items::FERMENTED_SPIDER_EYE));
            ingredients.push(Self::get_non_null(mappings, Items::GUNPOWDER));
            ingredients.push(Self::get_non_null(mappings, Items::DRAGON_BREATH));
            ingredients.push(Self::get_non_null(mappings, Items::SUGAR));
            ingredients.push(Self::get_non_null(mappings, Items::RABBIT_FOOT));
            ingredients.push(Self::get_non_null(mappings, Items::GLISTERING_MELON_SLICE));
            ingredients.push(Self::get_non_null(mappings, Items::SPIDER_EYE));
            ingredients.push(Self::get_non_null(mappings, Items::PUFFERFISH));
            ingredients.push(Self::get_non_null(mappings, Items::MAGMA_CREAM));
            ingredients.push(Self::get_non_null(mappings, Items::GOLDEN_CARROT));
            ingredients.push(Self::get_non_null(mappings, Items::BLAZE_POWDER));
            ingredients.push(Self::get_non_null(mappings, Items::GHAST_TEAR));
            ingredients.push(Self::get_non_null(mappings, Items::TURTLE_HELMET));
            ingredients.push(Self::get_non_null(mappings, Items::PHANTOM_MEMBRANE));
            // 1.21
            ingredients.push(Self::get_non_null(mappings, Items::STONE));
            ingredients.push(Self::get_non_null(mappings, Items::SLIME_BLOCK));
            ingredients.push(Self::get_non_null(mappings, Items::COBWEB));
            ingredients.push(Self::get_non_null(mappings, Items::BREEZE_ROD));

            let inputs = vec![
                Self::get_non_null(mappings, Items::POTION),
                Self::get_non_null(mappings, Items::SPLASH_POTION),
                Self::get_non_null(mappings, Items::LINGERING_POTION),
            ];

            let glass_bottle = Self::get_non_null(mappings, Items::GLASS_BOTTLE);

            let mut potion_mixes = HashSet::new();

            // Add all types of potions as inputs
            let filler_ingredient = &ingredients[0];
            for entry_input in &inputs {
                for potion in Potion::values() {
                    potion_mixes.insert(PotionMixData {
                        input_id: entry_input.bedrock_definition().runtime_id(),
                        input_meta: potion.bedrock_id(),
                        reagent_id: filler_ingredient.bedrock_definition().runtime_id(),
                        reagent_meta: filler_ingredient.bedrock_data(),
                        output_id: glass_bottle.bedrock_definition().runtime_id(),
                        output_meta: glass_bottle.bedrock_data(),
                    });
                }
            }

            // Add all brewing ingredients
            // Also adds glass bottle as input
            for ingredient in &ingredients {
                potion_mixes.insert(PotionMixData {
                    input_id: glass_bottle.bedrock_definition().runtime_id(),
                    input_meta: glass_bottle.bedrock_data(),
                    reagent_id: ingredient.bedrock_definition().runtime_id(),
                    reagent_meta: ingredient.bedrock_data(),
                    output_id: glass_bottle.bedrock_definition().runtime_id(),
                    output_meta: glass_bottle.bedrock_data(),
                });
            }

            all_potion_mixes.insert(*version, potion_mixes);
        }

        all_potion_mixes
        */
    }

    /// Gets a non-null item mapping, panicking if not found
    ///
    /// # Arguments
    /// * `mappings` - The item mappings
    /// * `java_item` - The Java item
    ///
    /// # Returns
    /// The item mapping
    ///
    /// # Panics
    /// Panics if the item mapping is not found
    ///
    /// Note: This helper is ready for use when the load() method is unblocked.
    #[allow(dead_code)]
    fn get_non_null(mappings: &ItemMappings, java_item: Item) -> ItemMapping {
        let java_id = java_item.java_id().unwrap_or(-1);
        mappings
            .get_by_java_id(java_id)
            .unwrap_or_else(|| {
                panic!(
                    "No item entry exists for java identifier: {}",
                    java_item.java_identifier
                )
            })
            .clone()
    }
}

/// Potion mix data for brewing stand
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub struct PotionMixData {
    pub input_id: i32,
    pub input_meta: i32,
    pub reagent_id: i32,
    pub reagent_meta: i32,
    pub output_id: i32,
    pub output_meta: i32,
}

