//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//!
//! Handles recipe unlocking from the Java server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A recipe entry to add
#[derive(Debug, Clone)]
pub struct RecipeEntry {
    /// Recipe ID
    pub id: i32,
    /// Recipe display data
    pub display: RecipeDisplay,
}

/// Recipe display types
#[derive(Debug, Clone)]
pub enum RecipeDisplay {
    /// Shaped crafting recipe
    CraftingShaped {
        width: i32,
        height: i32,
        ingredients: Vec<Vec<i32>>,
        result: i32,
    },
    /// Shapeless crafting recipe
    CraftingShapeless {
        ingredients: Vec<Vec<i32>>,
        result: i32,
    },
    /// Smithing recipe
    Smithing {
        template: Vec<i32>,
        base: Vec<i32>,
        addition: Vec<i32>,
        result: i32,
    },
    /// Other recipe type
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
        use bedrock_protocol_rs::packet::UnlockedRecipesPacket;

        if packet.entries.is_empty() {
            // Empty recipes packet - nothing to do
            return;
        }

        // Collect recipe IDs to unlock
        // Note: Full recipe translation would involve CraftingDataPacket,
        // but for basic functionality we can just unlock recipes by ID
        let recipe_ids: Vec<String> = packet
            .entries
            .iter()
            .map(|entry| format!("recipe_{}", entry.id))
            .collect();

        // Create appropriate packet based on replace flag
        let unlocked_packet = if packet.replace {
            UnlockedRecipesPacket::initial(recipe_ids.clone())
        } else {
            UnlockedRecipesPacket::newly_unlocked(recipe_ids.clone())
        };

        session.send_packet(&unlocked_packet);

        tracing::debug!(
            "Unlocked {} recipes (type={})",
            recipe_ids.len(),
            if packet.replace { "initial" } else { "new" }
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
