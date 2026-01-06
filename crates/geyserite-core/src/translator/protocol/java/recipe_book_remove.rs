//! Java recipe book remove translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookRemoveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookRemoveTranslator.java
//!
//! Handles recipe locking (removing from recipe book) from the Java server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java recipe book remove packet
#[derive(Debug, Clone)]
pub struct ClientboundRecipeBookRemovePacket {
    /// Recipe IDs to remove
    pub recipes: Vec<i32>,
}

/// Translator for Java recipe book remove packets
pub struct JavaRecipeBookRemoveTranslator;

impl PacketTranslator<ClientboundRecipeBookRemovePacket> for JavaRecipeBookRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookRemovePacket) {
        use bedrockrs_proto::v786::packets::UnlockedRecipesPacket;
        use bedrockrs_proto::v786::GamePackets;

        if packet.recipes.is_empty() {
            // Sending an empty list crashes the Bedrock client
            return;
        }

        // Map Java recipe IDs to Bedrock recipe IDs
        let recipe_ids: Vec<String> = packet
            .recipes
            .iter()
            .map(|id| format!("recipe_{}", id))
            .collect();

        // UnlockedRecipesPacket type 2 = REMOVE_UNLOCKED
        let remove_packet = UnlockedRecipesPacket {
            packet_type: 2u32, // REMOVE_UNLOCKED
            unlocked_recipes_list: recipe_ids.clone(),
        };

        session.queue_upstream_packet(GamePackets::UnlockedRecipes(remove_packet));

        tracing::debug!("Removed {} recipes from recipe book", recipe_ids.len());
    }
}

impl JavaRecipeBookRemoveTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaRecipeBookRemoveTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundRecipeBookRemovePacket {
            recipes: vec![1, 2, 3],
        };
        assert_eq!(packet.recipes.len(), 3);
    }

    #[test]
    fn test_empty_packet() {
        let packet = ClientboundRecipeBookRemovePacket { recipes: vec![] };
        assert!(packet.recipes.is_empty());
    }
}
