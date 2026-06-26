//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::collections::HashMap;

use uuid::Uuid;

use crate::inventory::{GeyserStonecutterData, ItemStackData};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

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

/// Netherite upgrade items mapping (diamond -> netherite)
const NETHERITE_UPGRADES: &[(&str, &str)] = &[
    ("minecraft:diamond_sword", "minecraft:netherite_sword"),
    ("minecraft:diamond_shovel", "minecraft:netherite_shovel"),
    ("minecraft:diamond_pickaxe", "minecraft:netherite_pickaxe"),
    ("minecraft:diamond_axe", "minecraft:netherite_axe"),
    ("minecraft:diamond_hoe", "minecraft:netherite_hoe"),
    ("minecraft:diamond_helmet", "minecraft:netherite_helmet"),
    (
        "minecraft:diamond_chestplate",
        "minecraft:netherite_chestplate",
    ),
    ("minecraft:diamond_leggings", "minecraft:netherite_leggings"),
    ("minecraft:diamond_boots", "minecraft:netherite_boots"),
];

/// Translator for Java update recipes packets
pub struct JavaUpdateRecipesTranslator;

impl PacketTranslator<ClientboundUpdateRecipesPacket> for JavaUpdateRecipesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateRecipesPacket) {
        use bedrock_protocol_rs::packet::{
            CraftingDataPacket, CraftingDataType, ItemData, RecipeData,
        };

        tracing::debug!(
            "Received {} stonecutter recipes, {} item sets",
            packet.stonecutter_recipes.len(),
            packet.item_sets.len()
        );

        // TODO: CraftingData uses v291 item format but v685+ clients expect ItemDescriptorWithCount.
        // Temporarily skip sending recipes to avoid crashing the client.
        tracing::warn!("Skipping CraftingData (update_recipes) - item descriptor format not yet ported for v685+");
        return;

        let mut net_id = session.last_recipe_net_id() as u32;
        let mut crafting_packet = CraftingDataPacket::new();

        // Check if using old smithing table (pre-1.20 style)
        let smithing_base = packet.item_sets.get("minecraft:smithing_base");
        let smithing_template = packet.item_sets.get("minecraft:smithing_template");
        let smithing_addition = packet.item_sets.get("minecraft:smithing_addition");

        let old_smithing_table =
            smithing_base.is_none() || smithing_template.is_none() || smithing_addition.is_none();

        if old_smithing_table {
            tracing::debug!("Using old smithing table workaround");
            // Add smithing transform recipes for diamond -> netherite upgrades
            add_smithing_transform_recipes(
                session,
                &mut crafting_packet.crafting_data,
                &mut net_id,
            );
        } else {
            // Send TrimDataPacket with trim patterns and materials
            send_trim_data_packet(session);

            // Add smithing trim recipe
            let mut trim_recipe = RecipeData::default();
            trim_recipe.recipe_type = CraftingDataType::SmithingTrim;
            trim_recipe.recipe_id = "minecraft:smithing_trim".to_string();
            trim_recipe.tag = "smithing_table".to_string();
            trim_recipe.net_id = net_id;
            net_id += 1;
            crafting_packet.crafting_data.push(trim_recipe);
        }

        session.set_old_smithing_table(old_smithing_table);

        // Process stonecutter recipes
        // Group by input item to create button mappings
        let mut stonecutter_by_input: HashMap<i32, Vec<&SelectableRecipe>> = HashMap::new();
        for recipe in &packet.stonecutter_recipes {
            match &recipe.input {
                RecipeInput::HolderSet { values } => {
                    for &item_id in values {
                        stonecutter_by_input
                            .entry(item_id)
                            .or_default()
                            .push(recipe);
                    }
                }
                RecipeInput::Tag { .. } => {
                    // Tag-based recipes would need tag resolution
                    // For now, skip these
                }
            }
        }

        // Create stonecutter recipes
        let mut stonecutter_count = 0;
        for (input_id, recipes) in &stonecutter_by_input {
            for (button_id, recipe) in recipes.iter().enumerate() {
                let (output_item, output_data) = match &recipe.recipe {
                    RecipeSlotDisplay::Item { item_id } => (
                        ItemData::new(*item_id, 1, 0),
                        Some(ItemStackData::new(*item_id, 1)),
                    ),
                    RecipeSlotDisplay::ItemStack { item_id, count, .. } => (
                        ItemData::new(*item_id, (*count).min(255) as u8, 0),
                        Some(ItemStackData::new(*item_id, *count)),
                    ),
                    _ => continue,
                };

                let recipe_net_id = net_id;

                // Create shapeless recipe for stonecutter
                let mut stonecutter_recipe = RecipeData::default();
                stonecutter_recipe.recipe_type = CraftingDataType::Shapeless;
                stonecutter_recipe.recipe_id = format!("stonecutter_{}_{}", input_id, button_id);
                stonecutter_recipe.tag = "stonecutter".to_string();
                stonecutter_recipe.uuid = Uuid::new_v4();
                stonecutter_recipe.net_id = recipe_net_id;
                stonecutter_recipe.inputs = vec![ItemData::new(*input_id, 1, 0)];
                stonecutter_recipe.outputs = vec![output_item];
                net_id += 1;
                stonecutter_count += 1;

                crafting_packet.crafting_data.push(stonecutter_recipe);

                // Store stonecutter recipe in cache for later lookup when crafting
                // The button_id is the button index in the stonecutter UI
                session.recipe_cache().add_stonecutter_recipe(
                    recipe_net_id as i32,
                    GeyserStonecutterData::new(button_id as i32, output_data),
                );
            }
        }

        // Update session's recipe net ID
        session.set_last_recipe_net_id(net_id as i32);

        // Send the crafting data packet
        let recipe_count = crafting_packet.crafting_data.len();
        session.send_packet(&crafting_packet);

        tracing::debug!(
            "Sent CraftingDataPacket with {} recipes ({} stonecutter)",
            recipe_count,
            stonecutter_count
        );
    }
}

/// Add smithing transform recipes for old smithing tables (diamond -> netherite)
fn add_smithing_transform_recipes(
    _session: &GeyserSession,
    recipes: &mut Vec<bedrock_protocol_rs::packet::RecipeData>,
    net_id: &mut u32,
) {
    use bedrock_protocol_rs::packet::{CraftingDataType, ItemData, RecipeData};

    // Add netherite upgrade recipes
    for (diamond, netherite) in NETHERITE_UPGRADES {
        // Create smithing transform recipe
        let mut recipe = RecipeData::default();
        recipe.recipe_type = CraftingDataType::SmithingTransform;
        recipe.recipe_id = format!("{}_smithing", netherite);
        recipe.tag = "smithing_table".to_string();
        recipe.net_id = *net_id;

        // Inputs: [template, base (diamond), addition (netherite ingot)]
        // For simplified implementation, we don't set item descriptors
        // A full implementation would use proper item mappings
        recipe.inputs = vec![
            ItemData::air(), // Template (upgrade template)
            ItemData::air(), // Base (diamond item)
            ItemData::air(), // Addition (netherite ingot)
        ];

        // Output: netherite item
        recipe.outputs = vec![ItemData::air()];

        *net_id += 1;
        recipes.push(recipe);

        tracing::trace!(
            "Added smithing transform recipe: {} -> {}",
            diamond,
            netherite
        );
    }
}

/// Send TrimDataPacket with armor trim patterns and materials
fn send_trim_data_packet(session: &GeyserSession) {
    use bedrock_protocol_rs::packet::{TrimDataPacket, TrimMaterial, TrimPattern};

    // Get trim patterns from registry cache
    let registry = session.registry_cache().read();

    let patterns: Vec<TrimPattern> = registry
        .trim_patterns()
        .values()
        .map(|p| TrimPattern::new(p.template_item.clone(), p.asset_id.clone()))
        .collect();

    // Trim material colors - Bedrock uses these for rendering
    fn get_material_color(material_id: &str) -> String {
        match material_id {
            "minecraft:amethyst" => "#9A5CC6".to_string(),
            "minecraft:copper" => "#B4684D".to_string(),
            "minecraft:diamond" => "#6EECD2".to_string(),
            "minecraft:emerald" => "#11A036".to_string(),
            "minecraft:gold" => "#DEB12D".to_string(),
            "minecraft:iron" => "#CECACA".to_string(),
            "minecraft:lapis" => "#416E97".to_string(),
            "minecraft:netherite" => "#625859".to_string(),
            "minecraft:quartz" => "#E3D4C4".to_string(),
            "minecraft:redstone" => "#971607".to_string(),
            _ => "#FFFFFF".to_string(), // Default white
        }
    }

    let materials: Vec<TrimMaterial> = registry
        .trim_materials()
        .values()
        .map(|m| {
            TrimMaterial::new(
                m.asset_name.clone(),
                get_material_color(&m.id),
                m.ingredient.clone(),
            )
        })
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
}
