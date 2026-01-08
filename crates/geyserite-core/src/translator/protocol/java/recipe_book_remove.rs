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
    /// Recipe IDs to remove (Java network IDs)
    pub recipes: Vec<i32>,
}

/// Translator for Java recipe book remove packets
pub struct JavaRecipeBookRemoveTranslator;

impl PacketTranslator<ClientboundRecipeBookRemovePacket> for JavaRecipeBookRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookRemovePacket) {
        use bedrock_protocol_rs::packet::UnlockedRecipesPacket;

        if packet.recipes.is_empty() {
            // Sending an empty list crashes the Bedrock client as of 1.20.60
            return;
        }

        // Look up Bedrock recipe IDs from the Java-to-Bedrock mapping
        let recipe_cache = session.recipe_cache();
        let mut bedrock_recipe_ids: Vec<String> = Vec::new();

        for &java_id in &packet.recipes {
            // Get all Bedrock recipe IDs that map to this Java recipe
            let bedrock_ids = recipe_cache.get_bedrock_ids(java_id);
            // Some recipes are not (un)lockable on Bedrock edition, like furnace or stonecutter recipes.
            // So we don't store/send these.
            bedrock_recipe_ids.extend(bedrock_ids);

            // Also remove from our cache (optional - Java doesn't do this but we can clean up)
            recipe_cache.remove_java_recipe(java_id);
        }

        if bedrock_recipe_ids.is_empty() {
            // No matching Bedrock recipes found - nothing to send
            tracing::debug!(
                "No Bedrock recipes to remove for {} Java recipe IDs",
                packet.recipes.len()
            );
            return;
        }

        let remove_packet = UnlockedRecipesPacket::remove(bedrock_recipe_ids.clone());
        session.send_packet(&remove_packet);

        tracing::debug!(
            "Removed {} Bedrock recipes (from {} Java recipes)",
            bedrock_recipe_ids.len(),
            packet.recipes.len()
        );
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
