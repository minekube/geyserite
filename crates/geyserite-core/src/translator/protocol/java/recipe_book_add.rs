//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//!
//! Handles recipe unlocking from the Java server. This translator processes recipe
//! displays from Java and sends CraftingDataPacket + UnlockedRecipesPacket to Bedrock.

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
    fn translate(&self, _session: &GeyserSession, packet: ClientboundRecipeBookAddPacket) {
        if packet.entries.is_empty() {
            return;
        }

        // TODO: Blocked on two missing pieces in bedrock-protocol-rs's CraftingDataPacket:
        // 1. `ItemDescriptorWithCount`/`ItemDescriptor` (DEFAULT/MOLANG/ITEM_TAG/DEFERRED
        //    variants) - CraftingDataSerializer_v685+ ingredients use this instead of a plain
        //    ItemData. See BedrockCodecHelper_v554.{read,write}Ingredient/ItemDescriptor in
        //    CloudburstMC/Protocol for the exact wire format.
        // 2. `RecipeUnlockingRequirement` (an UnlockingContext byte plus an optional ingredient
        //    list) - a field CraftingDataSerializer_v685 added to shaped/shapeless recipes that
        //    doesn't exist in RecipeData at all yet.
        // A prior attempt at this translator (removed here) also sent raw Java item network IDs
        // as Bedrock ItemData without going through item translation - that needs fixing too,
        // not just the wire format. Skip sending recipes until all of this is ported: an empty
        // UnlockedRecipesPacket is never sent (that crashes 1.20.60+ clients), so this just means
        // crafting doesn't work yet, not that the client fails to join.
        tracing::warn!(
            "Skipping CraftingData (recipe_book_add) - ItemDescriptorWithCount/RecipeUnlockingRequirement not yet ported"
        );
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
