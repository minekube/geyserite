//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::collections::HashMap;

use indexmap::IndexMap;

use bedrock_protocol_rs::packet::{
    CraftingDataPacket, CraftingDataType, ItemData, ItemDescriptorWithCount,
    RecipeData as BedrockRecipeData,
};
use geyserite_protocol_java::data::ResourceKey;

use crate::inventory::recipe::{GeyserStonecutterData, ItemStackData};
use crate::inventory::recipe_util::CARTOGRAPHY_RECIPES;
use crate::session::cache::tag_registry;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// Vanilla netherite upgrade recipes, used as a workaround on servers whose smithing table
/// doesn't send `minecraft:smithing_base`/`_template`/`_addition` item sets (pre-1.20 style).
///
/// Ported from `JavaUpdateRecipesTranslator.NETHERITE_UPGRADES`.
const NETHERITE_UPGRADES: &[&str] = &[
    "minecraft:netherite_sword",
    "minecraft:netherite_shovel",
    "minecraft:netherite_pickaxe",
    "minecraft:netherite_axe",
    "minecraft:netherite_hoe",
    "minecraft:netherite_helmet",
    "minecraft:netherite_chestplate",
    "minecraft:netherite_leggings",
    "minecraft:netherite_boots",
];

/// Item cost for villager trades (with predicate matching)
#[derive(Debug, Clone)]
pub struct ItemCost {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Optional component predicates
    pub components: HashMap<String, String>,
}

/// A selectable recipe entry
#[derive(Debug, Clone)]
pub struct SelectableRecipe {
    /// Input item set
    pub input: RecipeInput,
    /// Recipe result display
    pub recipe: RecipeSlotDisplay,
}

/// Recipe input definition
#[derive(Debug, Clone)]
pub enum RecipeInput {
    /// Holder set (list of items or tag)
    HolderSet { values: Vec<i32> },
    /// Tag reference
    Tag { tag: String },
}

/// Recipe slot display types
#[derive(Debug, Clone)]
pub enum RecipeSlotDisplay {
    /// Empty slot
    Empty,
    /// Specific item
    Item { item_id: i32 },
    /// Item stack with components
    ItemStack {
        item_id: i32,
        count: i32,
        components: HashMap<String, String>,
    },
    /// Tag reference
    Tag { tag: String },
    /// Smithing trim result
    SmithingTrim {
        base: Box<RecipeSlotDisplay>,
        material: Box<RecipeSlotDisplay>,
        pattern: Box<RecipeSlotDisplay>,
    },
    /// Display with remainder
    WithRemainder {
        input: Box<RecipeSlotDisplay>,
        remainder: Box<RecipeSlotDisplay>,
    },
    /// Composite display (multiple options)
    Composite { options: Vec<RecipeSlotDisplay> },
}

/// Java update recipes packet
#[derive(Debug, Clone)]
pub struct ClientboundUpdateRecipesPacket {
    /// Item sets by key
    pub item_sets: HashMap<String, Vec<i32>>,
    /// Stonecutter recipes
    pub stonecutter_recipes: Vec<SelectableRecipe>,
}

/// Translator for Java update recipes packets
pub struct JavaUpdateRecipesTranslator;

impl PacketTranslator<ClientboundUpdateRecipesPacket> for JavaUpdateRecipesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateRecipesPacket) {
        tracing::debug!(
            "Received {} stonecutter recipes, {} item sets",
            packet.stonecutter_recipes.len(),
            packet.item_sets.len()
        );

        let mut net_id = session.last_recipe_net_id();
        let mut crafting_data_packet = CraftingDataPacket::new();

        // Finish-configuration already sends this heavy base set immediately before the first
        // update. On subsequent updates the prior dynamic contents must be reset, so rebuild the
        // base recipes, cached crafting/smithing recipes, and versioned potion mixes first.
        if session.clean_recipes_required() {
            crafting_data_packet.clean_recipes = true;
            crafting_data_packet
                .crafting_data
                .extend(CARTOGRAPHY_RECIPES.iter().cloned());
            crafting_data_packet.potion_mix_data.extend(
                crate::registry::loader::PotionMixRegistryLoader::load_for_protocol(
                    session.protocol_version(),
                ),
            );

            for recipe in session.recipe_cache().crafting_recipes() {
                crafting_data_packet
                    .crafting_data
                    .extend(recipe.as_recipe_data(session));
            }
            for recipe in session.recipe_cache().smithing_recipes() {
                crafting_data_packet
                    .crafting_data
                    .extend(recipe.as_recipe_data(session));
            }
        }

        // This update adds a dynamic set that can differ next time; the next packet must reset
        // the client's known recipes before replacing it.
        session.set_clean_recipes_required(true);

        // Check if using old smithing table (pre-1.20 style).
        let smithing_base = packet.item_sets.get("minecraft:smithing_base");
        let smithing_template = packet.item_sets.get("minecraft:smithing_template");
        let smithing_addition = packet.item_sets.get("minecraft:smithing_addition");

        let old_smithing_table =
            smithing_base.is_none() || smithing_template.is_none() || smithing_addition.is_none();

        if old_smithing_table {
            add_smithing_transform_recipes(session, &mut crafting_data_packet, &mut net_id);
        } else {
            // BDS sends armor trim templates and materials before the CraftingDataPacket.
            send_trim_data_packet(session);

            // Identical smithing_trim recipe sent by BDS that uses tag-descriptors, as the
            // client seems to ignore the approach of using many default-descriptors (which we
            // do for smithing_transform above).
            let mut recipe = BedrockRecipeData {
                recipe_type: CraftingDataType::SmithingTrim,
                recipe_id: "minecraft:smithing_armor_trim".to_string(),
                tag: "smithing_table".to_string(),
                net_id: net_id as u32,
                inputs: vec![
                    ItemDescriptorWithCount::item_tag("minecraft:trim_templates", 1), // template
                    ItemDescriptorWithCount::item_tag("minecraft:trimmable_armors", 1), // base
                    ItemDescriptorWithCount::item_tag("minecraft:trim_materials", 1), // addition
                ],
                ..Default::default()
            };
            recipe.priority = 0;
            net_id += 1;
            crafting_data_packet.crafting_data.push(recipe);
        }

        tracing::debug!("Using old smithing table workaround? {}", old_smithing_table);
        session.set_old_smithing_table(old_smithing_table);

        // Group stonecutter recipes by resolved Java input item ID, preserving encounter order
        // (matches Java's Int2ObjectOpenHashMap insertion-order iteration).
        let mut raw_stonecutter_data: IndexMap<i32, Vec<&SelectableRecipe>> = IndexMap::new();
        for recipe in &packet.stonecutter_recipes {
            if !matches!(recipe.recipe, RecipeSlotDisplay::ItemStack { .. }) {
                tracing::warn!("Ignoring stonecutter recipe for weird output: {:?}", recipe);
                continue;
            }
            for ingredient in resolve_recipe_input(session, &recipe.input) {
                raw_stonecutter_data.entry(ingredient).or_default().push(recipe);
            }
        }

        let mut stonecutter_recipes_stored = 0usize;
        for (java_input, recipes) in &raw_stonecutter_data {
            let Some(mapping) = session.item_mappings().get_mapping(*java_input) else {
                continue;
            };
            if mapping.java_identifier == "minecraft:air" {
                // Modded?
                continue;
            }

            let mut button_id = 0i32;
            for recipe in recipes {
                let RecipeSlotDisplay::ItemStack { item_id, count, .. } = &recipe.recipe else {
                    continue;
                };

                let descriptor = ItemDescriptorWithCount::default_item_with_identifier(
                    mapping.bedrock_runtime_id,
                    0,
                    mapping.bedrock_identifier.clone(),
                    1,
                );
                let stack = crate::inventory::GeyserItemStack::new(*item_id, (*count).max(1));
                let output = ItemTranslator::translate_to_bedrock(session, &stack);
                if output.is_empty() {
                    // Probably modded items.
                    continue;
                }

                let recipe_net_id = net_id;
                net_id += 1;

                let mut shapeless = BedrockRecipeData::shapeless(
                    vec![descriptor],
                    vec![output.to_item_data()],
                    uuid::Uuid::new_v4(),
                );
                shapeless.recipe_id = format!("stonecutter_{}_{}", java_input, button_id);
                shapeless.tag = "stonecutter".to_string();
                shapeless.priority = 0;
                shapeless.net_id = recipe_net_id as u32;
                crafting_data_packet.crafting_data.push(shapeless);

                session.recipe_cache().add_stonecutter_recipe(
                    recipe_net_id,
                    GeyserStonecutterData::new(button_id, Some(ItemStackData::new(*item_id, *count))),
                );
                stonecutter_recipes_stored += 1;

                button_id += 1;
                // Currently, stone cutter recipes are not locked/unlocked on Bedrock; so no
                // need to cache their identifiers.
            }
        }

        session.send_packet(&crafting_data_packet);
        tracing::debug!(
            "Sent CraftingDataPacket with {} recipes ({} stonecutter)",
            crafting_data_packet.crafting_data.len(),
            stonecutter_recipes_stored
        );
        session.set_last_recipe_net_id(net_id);
        // Ported from: `session.setStonecutterRecipes(stonecutterRecipeMap)`, which transitions
        // Java's `getStonecutterRecipes()` from null to non-null - used by
        // `JavaFinishConfigurationTranslator` to know whether recipes have ever been received.
        session.recipe_cache().mark_recipes_received();
    }
}

/// Resolve a `RecipeInput` (either a direct holder set or a tag reference) to concrete Java
/// item IDs. Ported from `GeyserHolderSet.fromHolderSet(...).resolveRaw(session.getTagCache())`.
fn resolve_recipe_input(session: &GeyserSession, input: &RecipeInput) -> Vec<i32> {
    match input {
        RecipeInput::HolderSet { values } => values.clone(),
        RecipeInput::Tag { tag } => {
            let key = ResourceKey::parse(tag);
            session.tag_cache().get_raw(&tag_registry::item(), &key)
        }
    }
}

/// Add the vanilla netherite upgrade smithing recipes (pre-1.20 smithing table workaround).
///
/// Ported from `JavaUpdateRecipesTranslator.addSmithingTransformRecipes`.
fn add_smithing_transform_recipes(
    session: &GeyserSession,
    crafting_data_packet: &mut CraftingDataPacket,
    net_id: &mut i32,
) {
    let Some(template) =
        descriptor_from_identifier(session, "minecraft:netherite_upgrade_smithing_template")
    else {
        return;
    };

    for identifier in NETHERITE_UPGRADES {
        let diamond_identifier = identifier.replacen("netherite", "diamond", 1);
        let Some(base) = descriptor_from_identifier(session, &diamond_identifier) else {
            continue;
        };
        let Some(addition) = descriptor_from_identifier(session, "minecraft:netherite_ingot")
        else {
            continue;
        };
        let Some(result_mapping) = session.item_mappings().get_by_identifier(identifier) else {
            tracing::debug!("Unable to find item with identifier {}", identifier);
            continue;
        };

        let mut recipe = BedrockRecipeData {
            recipe_type: CraftingDataType::SmithingTransform,
            recipe_id: format!("{}_smithing", identifier),
            tag: "smithing_table".to_string(),
            net_id: *net_id as u32,
            inputs: vec![template.clone(), base, addition],
            outputs: vec![ItemData::new(result_mapping.bedrock_runtime_id, 1, 0)],
            ..Default::default()
        };
        recipe.priority = 0;
        *net_id += 1;
        crafting_data_packet.crafting_data.push(recipe);
    }
}

/// Look up a Java item identifier and build a `DefaultDescriptor` ingredient for it.
///
/// Ported from `JavaUpdateRecipesTranslator.getDescriptorFromId`.
fn descriptor_from_identifier(session: &GeyserSession, identifier: &str) -> Option<ItemDescriptorWithCount> {
    match session.item_mappings().get_by_identifier(identifier) {
        Some(mapping) => Some(ItemDescriptorWithCount::default_item_with_identifier(
            mapping.bedrock_runtime_id,
            0,
            mapping.bedrock_identifier.clone(),
            1,
        )),
        None => {
            tracing::debug!("Unable to find item with identifier {}", identifier);
            None
        }
    }
}

/// Send TrimDataPacket with armor trim patterns and materials
///
/// Ported from: `TrimRecipe.readTrimMaterial`/`readTrimPattern`'s callers building
/// `org.cloudburstmc.protocol.bedrock.data.TrimMaterial`/`TrimPattern`. As of this port, both
/// registry entry readers are real (`crate::inventory::trim_recipe::read_trim_material`/
/// `read_trim_pattern`, wired in `translator::protocol::java::registry_data`), so `color` is a
/// real legacy color code derived from each material's registry entry (not a hardcoded table),
/// and `item_name`/`template_item` are real `ItemMapping` bedrock identifiers (not the raw
/// `ingredient` item id) - see those functions' doc comments for the one remaining known gap
/// (`materialProviders()` always empty pending a separate, out-of-scope item-default-components
/// port, falling back to `ItemMapping::air()`'s identifier exactly as Java's own code does when
/// no provider is found).
fn send_trim_data_packet(session: &GeyserSession) {
    use bedrock_protocol_rs::packet::{TrimDataPacket, TrimMaterial, TrimPattern};

    // Get trim patterns from registry cache
    let registry = session.registry_cache().read();

    let patterns: Vec<TrimPattern> = registry
        .trim_patterns()
        .values()
        .map(|p| TrimPattern::new(p.template_item.clone(), p.id.clone()))
        .collect();

    let materials: Vec<TrimMaterial> = registry
        .trim_materials()
        .values()
        .map(|m| TrimMaterial::new(m.id.clone(), m.color.clone(), m.trim_item.clone()))
        .collect();

    drop(registry); // Release lock before sending packet

    let pattern_count = patterns.len();
    let material_count = materials.len();

    let trim_packet = TrimDataPacket {
        patterns,
        materials,
    };

    session.send_packet(&trim_packet);
    tracing::debug!(
        "Sent TrimDataPacket with {} patterns and {} materials",
        pattern_count,
        material_count
    );
}

impl JavaUpdateRecipesTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaUpdateRecipesTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundUpdateRecipesPacket {
            item_sets: HashMap::new(),
            stonecutter_recipes: vec![],
        };
        assert!(packet.stonecutter_recipes.is_empty());
    }

    #[test]
    fn test_netherite_upgrades_list_matches_diamond_replacement() {
        for identifier in NETHERITE_UPGRADES {
            assert!(identifier.starts_with("minecraft:netherite_"));
            let diamond = identifier.replacen("netherite", "diamond", 1);
            assert!(diamond.starts_with("minecraft:diamond_"));
        }
    }
}
