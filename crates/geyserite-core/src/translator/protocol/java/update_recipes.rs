//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use bedrock_protocol_rs::packet::{
    CraftingDataPacket, CraftingDataType, ItemData, ItemDescriptorWithCount,
    RecipeData as BedrockRecipeData, RecipeUnlockingRequirement,
};
use geyserite_protocol_java::data::{ItemStackTemplate, ResourceKey};
use geyserite_protocol_java::packets::clientbound::HolderSet;
pub use geyserite_protocol_java::packets::clientbound::ClientboundUpdateRecipesPacket;

use crate::inventory::recipe::{GeyserStonecutterData, SlotDisplay};
use crate::inventory::recipe_util::{from_item, CARTOGRAPHY_RECIPES};
use crate::inventory::GeyserItemStack;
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

            // A recipe is there once for each network id it has on Bedrock
            let mut known = HashSet::new();
            for recipe in session.recipe_cache().crafting_recipes() {
                if !known.insert(recipe.net_id()) {
                    continue;
                }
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
        let old_smithing_table =
            ["minecraft:smithing_base", "minecraft:smithing_template", "minecraft:smithing_addition"]
                .iter()
                .any(|set| !packet.item_sets.iter().any(|(key, _)| key == set));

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
        let mut raw_stonecutter_data: IndexMap<i32, Vec<&ItemStackTemplate>> = IndexMap::new();
        for recipe in &packet.stonecutter_recipes {
            // Hardcoding the heck out of this until we see different examples of how this works.
            let SlotDisplay::ItemStack(output) = &recipe.result else {
                tracing::warn!("Ignoring stonecutter recipe for weird output: {recipe:?}");
                continue;
            };
            for ingredient in resolve_input(session, &recipe.input) {
                raw_stonecutter_data.entry(ingredient).or_default().push(output);
            }
        }

        let mut stonecutter_recipes = HashMap::new();
        for (java_input, outputs) in raw_stonecutter_data {
            let descriptor = from_item(session, java_input);
            if descriptor.is_empty() {
                // Modded?
                continue;
            }
            let mut button_id = 0;
            for java_output in outputs {
                let output = ItemTranslator::translate_to_bedrock(
                    session,
                    &GeyserItemStack::from_template(java_output),
                );
                if output.is_empty() {
                    // Probably modded items
                    continue;
                }

                // We need to register stonecutting recipes, so they show up on Bedrock. They are
                // in the order of the server, which is the one of the buttons.
                let mut shapeless = BedrockRecipeData::shapeless(
                    vec![descriptor.clone()],
                    vec![output.to_item_data()],
                    uuid::Uuid::new_v4(),
                );
                shapeless.recipe_id = format!("stonecutter_{java_input}_{button_id}");
                shapeless.tag = "stonecutter".to_string();
                shapeless.net_id = net_id as u32;
                shapeless.requirement = RecipeUnlockingRequirement::invalid();
                crafting_data_packet.crafting_data.push(shapeless);

                // Save the button to press and the output for when it is crafted. Stonecutter
                // recipes are not (un)locked on Bedrock, so their identifiers aren't needed.
                let recipe = GeyserStonecutterData { button_id, output: java_output.clone() };
                stonecutter_recipes.insert(net_id, recipe);
                net_id += 1;
                button_id += 1;
            }
        }

        session.send_packet(&crafting_data_packet);
        session.recipe_cache().set_stonecutter_recipes(stonecutter_recipes);
        session.set_last_recipe_net_id(net_id);
    }
}

/// The Java ids of the items that can be cut
///
/// Ported from: `GeyserHolderSet.resolveRaw`
fn resolve_input(session: &GeyserSession, input: &HolderSet) -> Vec<i32> {
    match input {
        HolderSet::Direct(items) => items.clone(),
        HolderSet::Tag(tag) => {
            session.tag_cache().get_raw(&tag_registry::item(), &ResourceKey::parse(tag))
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
    let template = descriptor_from_identifier(session, "minecraft:netherite_upgrade_smithing_template");

    for identifier in NETHERITE_UPGRADES {
        let diamond_identifier = identifier.replacen("netherite", "diamond", 1);
        let base = descriptor_from_identifier(session, &diamond_identifier);
        let addition = descriptor_from_identifier(session, "minecraft:netherite_ingot");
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
fn descriptor_from_identifier(session: &GeyserSession, identifier: &str) -> ItemDescriptorWithCount {
    match session.item_mappings().get_by_identifier(identifier) {
        Some(mapping) => from_item(session, mapping.java_id),
        None => {
            tracing::debug!("Unable to find item with identifier {identifier}");
            ItemDescriptorWithCount::empty()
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
    use geyserite_protocol_java::packets::clientbound::StonecutterRecipeEntry;

    use super::*;

    #[tokio::test]
    async fn the_stonecutter_gives_the_item_with_its_components() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let mut data_components = geyserite_protocol_java::data::DataComponents::new();
        data_components.set_custom_name("Fancy".to_string());
        let output = |name, count, data_components| StonecutterRecipeEntry {
            input: HolderSet::Direct(vec![id("minecraft:stone")]),
            result: SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: id(name),
                count,
                data_components,
            }),
        };
        let first = session.last_recipe_net_id();
        let packet = || ClientboundUpdateRecipesPacket {
            item_sets: Vec::new(),
            stonecutter_recipes: vec![
                output("minecraft:stone_slab", 2, Default::default()),
                output("minecraft:stone_bricks", 1, data_components.clone()),
            ],
        };
        JavaUpdateRecipesTranslator.translate(&session, packet());

        // After the upgrades of the old smithing table
        let first = first + NETHERITE_UPGRADES.len() as i32;
        let cache = session.recipe_cache();
        let slab = cache.get_stonecutter_recipe(first).unwrap();
        assert_eq!((slab.button_id, slab.output.count), (0, 2));
        let bricks = cache.get_stonecutter_recipe(first + 1).unwrap();
        assert_eq!(bricks.button_id, 1);
        assert_eq!(bricks.output.data_components, data_components);

        // The next update takes the place of this one
        JavaUpdateRecipesTranslator.translate(&session, packet());
        assert!(cache.get_stonecutter_recipe(first).is_none());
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
