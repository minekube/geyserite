//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::collections::HashMap;

use bedrockrs_proto::v786::enums::{
    CraftingDataEntryType, DefaultDescriptor, ItemDescriptorType, ItemTagDescriptor,
};
use bedrockrs_proto::v786::packets::{CraftingDataPacket, TrimDataPacket, TrimMaterial, TrimPattern};
use bedrockrs_proto::v786::types::{
    CraftingDataEntry, NetworkItemInstanceDescriptor, RecipeIngredient, RecipeUnlockingRequirement,
    ShapelessRecipe, SmithingTransformRecipe, SmithingTrimRecipe,
};
use bedrockrs_proto::v786::GamePackets;
use uuid::Uuid;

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
    ("minecraft:diamond_chestplate", "minecraft:netherite_chestplate"),
    ("minecraft:diamond_leggings", "minecraft:netherite_leggings"),
    ("minecraft:diamond_boots", "minecraft:netherite_boots"),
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
        let mut crafting_entries = Vec::new();

        // Check if using old smithing table (pre-1.20 style)
        let smithing_base = packet.item_sets.get("minecraft:smithing_base");
        let smithing_template = packet.item_sets.get("minecraft:smithing_template");
        let smithing_addition = packet.item_sets.get("minecraft:smithing_addition");

        let old_smithing_table =
            smithing_base.is_none() || smithing_template.is_none() || smithing_addition.is_none();

        if old_smithing_table {
            tracing::debug!("Using old smithing table workaround");
            // Add netherite upgrade recipes manually
            add_netherite_upgrade_recipes(&mut crafting_entries, &mut net_id);
        } else {
            // Send TrimDataPacket with trim patterns and materials
            send_trim_data_packet(session);

            // Add smithing trim recipe using item tags
            let smithing_trim = CraftingDataEntry {
                crafting_type: CraftingDataEntryType::SmithingTrimRecipe {
                    smithing_trim_recipe: SmithingTrimRecipe {
                        recipe_id: "minecraft:smithing_trim".to_string(),
                        template_ingredient: RecipeIngredient {
                            item_descriptor: ItemDescriptorType::ItemTag(ItemTagDescriptor {
                                item_tag: "minecraft:trim_templates".to_string(),
                            }),
                            stack_size: 1,
                        },
                        base_ingredient: RecipeIngredient {
                            item_descriptor: ItemDescriptorType::ItemTag(ItemTagDescriptor {
                                item_tag: "minecraft:trimmable_armors".to_string(),
                            }),
                            stack_size: 1,
                        },
                        addition_ingredient: RecipeIngredient {
                            item_descriptor: ItemDescriptorType::ItemTag(ItemTagDescriptor {
                                item_tag: "minecraft:trim_materials".to_string(),
                            }),
                            stack_size: 1,
                        },
                        tag: "smithing_table".to_string(),
                    },
                    net_id,
                },
            };
            crafting_entries.push(smithing_trim);
            net_id += 1;
        }

        session.set_old_smithing_table(old_smithing_table);

        // Process stonecutter recipes
        // Group by input item to create button mappings
        let mut stonecutter_by_input: HashMap<i32, Vec<&SelectableRecipe>> = HashMap::new();
        for recipe in &packet.stonecutter_recipes {
            match &recipe.input {
                RecipeInput::HolderSet { values } => {
                    for &item_id in values {
                        stonecutter_by_input.entry(item_id).or_default().push(recipe);
                    }
                }
                RecipeInput::Tag { .. } => {
                    // Tag-based recipes would need tag resolution
                    // For now, skip these
                }
            }
        }

        // Create stonecutter recipes for Bedrock
        for (input_id, recipes) in stonecutter_by_input {
            for (button_id, recipe) in recipes.into_iter().enumerate() {
                let output_id = match &recipe.recipe {
                    RecipeSlotDisplay::Item { item_id } => *item_id,
                    RecipeSlotDisplay::ItemStack { item_id, .. } => *item_id,
                    _ => continue,
                };

                let stonecutter_recipe = CraftingDataEntry {
                    crafting_type: CraftingDataEntryType::ShapelessRecipe {
                        shapeless_recipe: ShapelessRecipe {
                            recipe_unique_id: format!("stonecutter_{}_{}", input_id, button_id),
                            ingredient_list: vec![RecipeIngredient {
                                item_descriptor: ItemDescriptorType::Default(DefaultDescriptor {
                                    item_id: input_id as i16,
                                    aux_value: 0,
                                }),
                                stack_size: 1,
                            }],
                            production_list: vec![NetworkItemInstanceDescriptor::new(
                                output_id,
                                1, // stack size
                                0, // aux value
                                0, // block runtime id
                            )],
                            recipe_id: Uuid::new_v4(),
                            recipe_tag: "stonecutter".to_string(),
                            priority: 0,
                            unlocking_requirement: RecipeUnlockingRequirement::always_unlocked(),
                        },
                        net_id,
                    },
                };
                crafting_entries.push(stonecutter_recipe);
                net_id += 1;
            }
        }

        // Update session's recipe net ID
        session.set_last_recipe_net_id(net_id);

        // Send CraftingDataPacket to client
        let crafting_packet = CraftingDataPacket {
            crafting_entries,
            potion_mixes: Vec::new(),      // TODO: Add potion mixes from registry
            container_mixes: Vec::new(),   // TODO: Add container mixes
            material_reducers: Vec::new(), // Education Edition only
            clear_recipes: false,
        };

        session.queue_upstream_packet(GamePackets::CraftingData(crafting_packet));
        tracing::debug!("Sent CraftingDataPacket with {} recipes", net_id);
    }
}

/// Add netherite upgrade recipes for old smithing table (pre-1.20)
fn add_netherite_upgrade_recipes(entries: &mut Vec<CraftingDataEntry>, net_id: &mut i32) {
    for (diamond_item, netherite_item) in NETHERITE_UPGRADES {
        let recipe = CraftingDataEntry {
            crafting_type: CraftingDataEntryType::SmithingTransformRecipe {
                smithing_transform_recipe: SmithingTransformRecipe {
                    recipe_id: format!("{}_smithing", netherite_item),
                    template_ingredient: RecipeIngredient {
                        item_descriptor: ItemDescriptorType::Default(DefaultDescriptor {
                            // Upgrade template item ID - in practice this needs to be looked up
                            // from the item registry. Using a placeholder.
                            item_id: 0,
                            aux_value: 0,
                        }),
                        stack_size: 1,
                    },
                    base_ingredient: RecipeIngredient {
                        item_descriptor: ItemDescriptorType::Default(DefaultDescriptor {
                            // Diamond item - needs proper item ID lookup
                            item_id: 0,
                            aux_value: 0,
                        }),
                        stack_size: 1,
                    },
                    addition_ingredient: RecipeIngredient {
                        item_descriptor: ItemDescriptorType::Default(DefaultDescriptor {
                            // Netherite ingot - needs proper item ID lookup
                            item_id: 0,
                            aux_value: 0,
                        }),
                        stack_size: 1,
                    },
                    // Netherite item - needs proper item ID lookup from registry
                    result: NetworkItemInstanceDescriptor::new(0, 1, 0, 0),
                    tag: "smithing_table".to_string(),
                },
                net_id: *net_id,
            },
        };
        entries.push(recipe);
        *net_id += 1;

        // Log that we need proper item registry integration
        tracing::trace!(
            "Added placeholder smithing recipe: {} -> {}",
            diamond_item,
            netherite_item
        );
    }
}

/// Send TrimDataPacket with armor trim patterns and materials
fn send_trim_data_packet(session: &GeyserSession) {
    // TODO: Get trim patterns and materials from registry cache
    // For now, send an empty packet - the client will use its built-in data
    let trim_packet = TrimDataPacket {
        trim_pattern_list: Vec::new(), // TODO: Populate from session.registry_cache().trim_patterns()
        trim_material_list: Vec::new(), // TODO: Populate from session.registry_cache().trim_materials()
    };

    session.queue_upstream_packet(GamePackets::TrimData(trim_packet));
    tracing::trace!("Sent TrimDataPacket");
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
