//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::collections::HashMap;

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

/// Translator for Java update recipes packets
pub struct JavaUpdateRecipesTranslator;

impl PacketTranslator<ClientboundUpdateRecipesPacket> for JavaUpdateRecipesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateRecipesPacket) {
        tracing::debug!(
            "Received {} stonecutter recipes, {} item sets",
            packet.stonecutter_recipes.len(),
            packet.item_sets.len()
        );

        // Check if using old smithing table (pre-1.20 style) - this and the trim data below
        // are independent of CraftingDataPacket, so they aren't affected by the blocker below.
        let smithing_base = packet.item_sets.get("minecraft:smithing_base");
        let smithing_template = packet.item_sets.get("minecraft:smithing_template");
        let smithing_addition = packet.item_sets.get("minecraft:smithing_addition");

        let old_smithing_table =
            smithing_base.is_none() || smithing_template.is_none() || smithing_addition.is_none();

        if !old_smithing_table {
            // Send TrimDataPacket with trim patterns and materials
            send_trim_data_packet(session);
        }

        session.set_old_smithing_table(old_smithing_table);

        // TODO: Blocked on the same missing bedrock-protocol-rs infrastructure as
        // JavaRecipeBookAddTranslator (see recipe_book_add.rs): `ItemDescriptorWithCount`/
        // `ItemDescriptor` for v685+ ingredients, plus `RecipeUnlockingRequirement`. Both the
        // smithing-transform recipes (old smithing table workaround) and the stonecutter
        // recipes here are CraftingDataType::Shapeless/SmithingTransform under the hood, which
        // go through that same broken ingredient path in bedrock-protocol-rs's
        // CraftingDataPacket - a prior attempt at the smithing-transform recipes also only ever
        // sent ItemData::air() placeholders (no real item mapping), so there's nothing working
        // to preserve here either. Skip sending crafting data until this is ported; stonecutter
        // recipes just won't appear in the UI in the meantime.
        tracing::warn!(
            "Skipping CraftingData (update_recipes) - ItemDescriptorWithCount/RecipeUnlockingRequirement not yet ported"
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
