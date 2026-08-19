//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//!
//! Handles recipe unlocking from the Java server. This translator processes recipe
//! displays from Java and sends CraftingDataPacket + UnlockedRecipesPacket to Bedrock.

use uuid::Uuid;

use crate::inventory::{
    GeyserShapedRecipe, GeyserShapelessRecipe, GeyserSmithingRecipe, RecipeData, SlotDisplay,
};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A recipe entry to add
#[derive(Debug, Clone)]
pub struct RecipeEntry {
    /// Recipe ID (network ID from Java)
    pub id: i32,
    /// Recipe display data
    pub display: RecipeDisplay,
}

/// Recipe display types
///
/// Ported from MCProtocolLib's RecipeDisplay variants.
#[derive(Debug, Clone)]
pub enum RecipeDisplay {
    /// Shaped crafting recipe
    CraftingShaped {
        width: i32,
        height: i32,
        /// Ingredients as lists of item IDs (composite slots)
        ingredients: Vec<Vec<i32>>,
        /// Result item ID
        result: i32,
        /// Result count
        result_count: i32,
    },
    /// Shapeless crafting recipe
    CraftingShapeless {
        /// Ingredients as lists of item IDs (composite slots)
        ingredients: Vec<Vec<i32>>,
        /// Result item ID
        result: i32,
        /// Result count
        result_count: i32,
    },
    /// Smithing recipe
    Smithing {
        template: Vec<i32>,
        base: Vec<i32>,
        addition: Vec<i32>,
        result: i32,
        /// Whether this is a trim recipe (vs transform)
        is_trim: bool,
    },
    /// Stonecutter recipe (handled in UpdateRecipes)
    Stonecutter,
    /// Furnace/smelting recipe
    Furnace { input: i32, result: i32 },
    /// Other recipe type (not sent to Bedrock)
    Other,
}

/// Java recipe book add packet
#[derive(Debug, Clone)]
pub struct ClientboundRecipeBookAddPacket {
    /// Whether to replace existing recipes
    pub replace: bool,
    /// Recipes to add
    pub entries: Vec<RecipeEntry>,
}

/// Translator for Java recipe book add packets
pub struct JavaRecipeBookAddTranslator;

impl PacketTranslator<ClientboundRecipeBookAddPacket> for JavaRecipeBookAddTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookAddPacket) {
        use bedrock_protocol_rs::packet::{
            CraftingDataPacket, CraftingDataType, ItemData, RecipeData as BedrockRecipeData,
            UnlockedRecipesPacket,
        };

        if packet.entries.is_empty() {
            return;
        }

        // TODO: CraftingData uses v291 item format but v685+ clients expect ItemDescriptorWithCount.
        // Temporarily skip sending recipes to avoid crashing the client.
        // This means crafting won't work, but the client can join.
        tracing::warn!("Skipping CraftingData (recipe_book_add) - item descriptor format not yet ported for v685+");
        return;

        let mut net_id = session.last_recipe_net_id() as u32;
        let mut crafting_packet = CraftingDataPacket::new();
        let mut unlocked_recipe_ids: Vec<String> = Vec::new();
        let recipe_cache = session.recipe_cache();

        for entry in &packet.entries {
            match &entry.display {
                RecipeDisplay::CraftingShaped {
                    width,
                    height,
                    ingredients,
                    result,
                    result_count,
                } => {
                    // Convert ingredients to SlotDisplay for storage
                    let slot_ingredients: Vec<SlotDisplay> = ingredients
                        .iter()
                        .map(|items| {
                            if items.is_empty() {
                                SlotDisplay::Empty
                            } else if items.len() == 1 {
                                SlotDisplay::Item(items[0])
                            } else {
                                SlotDisplay::Composite(
                                    items.iter().map(|&id| SlotDisplay::Item(id)).collect(),
                                )
                            }
                        })
                        .collect();

                    let output = SlotDisplay::ItemStack {
                        item_id: *result,
                        count: *result_count,
                        nbt: None,
                    };

                    // Create GeyserShapedRecipe for cache
                    let geyser_recipe = GeyserShapedRecipe::new(
                        *width,
                        *height,
                        slot_ingredients.clone(),
                        output.clone(),
                    );

                    // Create Bedrock recipe
                    let recipe_id = format!("{}_{}", entry.id, 0);
                    let recipe_net_id = net_id;
                    net_id += 1;

                    let mut bedrock_recipe = BedrockRecipeData::default();
                    bedrock_recipe.recipe_type = CraftingDataType::Shaped;
                    bedrock_recipe.recipe_id = recipe_id.clone();
                    bedrock_recipe.tag = "crafting_table".to_string();
                    bedrock_recipe.uuid = Uuid::new_v4();
                    bedrock_recipe.net_id = recipe_net_id;
                    bedrock_recipe.width = *width;
                    bedrock_recipe.height = *height;

                    // Convert ingredients to ItemData (simplified - first item of each slot)
                    bedrock_recipe.inputs = ingredients
                        .iter()
                        .map(|items| {
                            if items.is_empty() {
                                ItemData::air()
                            } else {
                                ItemData::new(items[0], 1, 0)
                            }
                        })
                        .collect();

                    bedrock_recipe.outputs =
                        vec![ItemData::new(*result, (*result_count).min(255) as u8, 0)];

                    crafting_packet.crafting_data.push(bedrock_recipe);
                    unlocked_recipe_ids.push(recipe_id.clone());

                    // Store in cache
                    recipe_cache.add_crafting_recipe(
                        recipe_net_id as i32,
                        RecipeData::Shaped(geyser_recipe),
                    );
                    recipe_cache.add_java_to_bedrock_mapping(entry.id, recipe_id);
                }
                RecipeDisplay::CraftingShapeless {
                    ingredients,
                    result,
                    result_count,
                } => {
                    // Convert ingredients to SlotDisplay
                    let slot_ingredients: Vec<SlotDisplay> = ingredients
                        .iter()
                        .map(|items| {
                            if items.is_empty() {
                                SlotDisplay::Empty
                            } else if items.len() == 1 {
                                SlotDisplay::Item(items[0])
                            } else {
                                SlotDisplay::Composite(
                                    items.iter().map(|&id| SlotDisplay::Item(id)).collect(),
                                )
                            }
                        })
                        .collect();

                    let output = SlotDisplay::ItemStack {
                        item_id: *result,
                        count: *result_count,
                        nbt: None,
                    };

                    // Create GeyserShapelessRecipe for cache
                    let geyser_recipe =
                        GeyserShapelessRecipe::new(slot_ingredients.clone(), output.clone());

                    // Create Bedrock recipe
                    let recipe_id = format!("{}_{}", entry.id, 0);
                    let recipe_net_id = net_id;
                    net_id += 1;

                    let mut bedrock_recipe = BedrockRecipeData::default();
                    bedrock_recipe.recipe_type = CraftingDataType::Shapeless;
                    bedrock_recipe.recipe_id = recipe_id.clone();
                    bedrock_recipe.tag = "crafting_table".to_string();
                    bedrock_recipe.uuid = Uuid::new_v4();
                    bedrock_recipe.net_id = recipe_net_id;

                    // Convert ingredients to ItemData
                    bedrock_recipe.inputs = ingredients
                        .iter()
                        .map(|items| {
                            if items.is_empty() {
                                ItemData::air()
                            } else {
                                ItemData::new(items[0], 1, 0)
                            }
                        })
                        .collect();

                    bedrock_recipe.outputs =
                        vec![ItemData::new(*result, (*result_count).min(255) as u8, 0)];

                    crafting_packet.crafting_data.push(bedrock_recipe);
                    unlocked_recipe_ids.push(recipe_id.clone());

                    // Store in cache
                    recipe_cache.add_crafting_recipe(
                        recipe_net_id as i32,
                        RecipeData::Shapeless(geyser_recipe),
                    );
                    recipe_cache.add_java_to_bedrock_mapping(entry.id, recipe_id);
                }
                RecipeDisplay::Smithing {
                    template,
                    base,
                    addition,
                    result,
                    is_trim,
                } => {
                    if *is_trim {
                        // Skip trim recipes - Bedrock gets these from TrimDataPacket
                        continue;
                    }

                    // Create SlotDisplays for the smithing recipe
                    let template_slot = if template.is_empty() {
                        SlotDisplay::Empty
                    } else if template.len() == 1 {
                        SlotDisplay::Item(template[0])
                    } else {
                        SlotDisplay::Composite(
                            template.iter().map(|&id| SlotDisplay::Item(id)).collect(),
                        )
                    };

                    let base_slot = if base.is_empty() {
                        SlotDisplay::Empty
                    } else if base.len() == 1 {
                        SlotDisplay::Item(base[0])
                    } else {
                        SlotDisplay::Composite(
                            base.iter().map(|&id| SlotDisplay::Item(id)).collect(),
                        )
                    };

                    let addition_slot = if addition.is_empty() {
                        SlotDisplay::Empty
                    } else if addition.len() == 1 {
                        SlotDisplay::Item(addition[0])
                    } else {
                        SlotDisplay::Composite(
                            addition.iter().map(|&id| SlotDisplay::Item(id)).collect(),
                        )
                    };

                    let output_slot = SlotDisplay::Item(*result);

                    // Create smithing recipe for cache
                    let geyser_recipe = GeyserSmithingRecipe::new(
                        template_slot,
                        base_slot,
                        addition_slot,
                        output_slot,
                    );

                    // Create Bedrock smithing transform recipe
                    let recipe_id = format!("{}_smithing", entry.id);
                    let recipe_net_id = net_id;
                    net_id += 1;

                    let mut bedrock_recipe = BedrockRecipeData::default();
                    bedrock_recipe.recipe_type = CraftingDataType::SmithingTransform;
                    bedrock_recipe.recipe_id = recipe_id.clone();
                    bedrock_recipe.tag = "smithing_table".to_string();
                    bedrock_recipe.net_id = recipe_net_id;

                    // Inputs: [template, base, addition]
                    bedrock_recipe.inputs = vec![
                        if template.is_empty() {
                            ItemData::air()
                        } else {
                            ItemData::new(template[0], 1, 0)
                        },
                        if base.is_empty() {
                            ItemData::air()
                        } else {
                            ItemData::new(base[0], 1, 0)
                        },
                        if addition.is_empty() {
                            ItemData::air()
                        } else {
                            ItemData::new(addition[0], 1, 0)
                        },
                    ];

                    bedrock_recipe.outputs = vec![ItemData::new(*result, 1, 0)];

                    crafting_packet.crafting_data.push(bedrock_recipe);

                    // Store smithing recipe
                    recipe_cache.add_smithing_recipe(geyser_recipe);
                    recipe_cache.add_java_to_bedrock_mapping(entry.id, recipe_id);
                }
                RecipeDisplay::Stonecutter => {
                    // Stonecutter recipes are handled in JavaUpdateRecipesTranslator
                }
                RecipeDisplay::Furnace { .. } => {
                    // Furnace recipes work automatically on Bedrock
                }
                RecipeDisplay::Other => {
                    // Unknown recipe type - skip
                }
            }
        }

        // Only send if we have recipes to unlock
        // Sending an empty list crashes the client as of 1.20.60
        if !unlocked_recipe_ids.is_empty() {
            session.send_packet(&crafting_packet);

            let unlocked_packet = if packet.replace {
                UnlockedRecipesPacket::initial(unlocked_recipe_ids.clone())
            } else {
                UnlockedRecipesPacket::newly_unlocked(unlocked_recipe_ids.clone())
            };

            session.send_packet(&unlocked_packet);

            tracing::debug!(
                "Sent {} crafting recipes and unlocked {} recipes (type={})",
                crafting_packet.crafting_data.len(),
                unlocked_recipe_ids.len(),
                if packet.replace { "initial" } else { "new" }
            );
        }

        // Update session's recipe net ID
        session.set_last_recipe_net_id(net_id as i32);
    }
}

impl JavaRecipeBookAddTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaRecipeBookAddTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundRecipeBookAddPacket {
            replace: false,
            entries: vec![],
        };
        assert!(!packet.replace);
    }
}
