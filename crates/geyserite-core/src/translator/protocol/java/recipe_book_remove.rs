//! Java recipe book remove translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookRemoveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookRemoveTranslator.java

use bedrock_protocol_rs::packet::UnlockedRecipesPacket;
use geyserite_protocol_java::packets::ClientboundRecipeBookRemovePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaRecipeBookRemoveTranslator;

impl PacketTranslator<ClientboundRecipeBookRemovePacket> for JavaRecipeBookRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookRemovePacket) {
        // The recipes stay known, the server may unlock them again. Bedrock can't lock some of
        // them, like those of a furnace, so they have no ids.
        let cache = session.recipe_cache();
        let recipes: Vec<_> =
            packet.recipes.into_iter().flat_map(|recipe| cache.get_bedrock_ids(recipe)).collect();
        // An empty list crashes the client since 1.20.60
        if !recipes.is_empty() {
            session.send_packet(&UnlockedRecipesPacket::remove(recipes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn removed_recipes_are_locked_and_stay_known() {
        let session = GeyserSession::for_test().await;
        let cache = session.recipe_cache();
        cache.set_java_to_bedrock_mapping(1, vec!["a".to_string(), "b".to_string()]);
        cache.set_java_to_bedrock_mapping(2, Vec::new());
        let remove = |recipes: &[i32]| {
            let packet = ClientboundRecipeBookRemovePacket { recipes: recipes.to_vec() };
            JavaRecipeBookRemoveTranslator.translate(&session, packet);
            session.take_sent::<UnlockedRecipesPacket>()
        };

        assert!(remove(&[]).is_empty() && remove(&[2, 3]).is_empty());
        for _ in 0..2 {
            assert_eq!(remove(&[1, 2])[0].unlocked_recipes, ["a", "b"]);
        }
        assert!(cache.has_java_recipe(1));
    }
}
