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
        let recipes = cache.bedrock_ids(&packet.recipes);
        // An empty list crashes the client since 1.20.60
        if !recipes.is_empty() {
            session.send_packet(&UnlockedRecipesPacket::remove(recipes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::recipe::{RecipeDisplayData, SlotDisplay};
    use crate::inventory::recipe_cache::StoredRecipe;

    #[tokio::test]
    async fn removed_recipes_are_locked_and_stay_known() {
        let session = GeyserSession::for_test().await;
        let cache = session.recipe_cache();
        let display = RecipeDisplayData::Shapeless {
            ingredients: Vec::new(),
            result: SlotDisplay::Item(1),
            crafting_station: SlotDisplay::Empty,
        };
        let mut recipes = cache.new_recipes(5);
        recipes.add(1, StoredRecipe::new(&display, 0), 2);
        recipes.add(2, StoredRecipe::new(&display, 0), 0);
        cache.add_to_book(recipes);
        let remove = |recipes: &[i32]| {
            let packet = ClientboundRecipeBookRemovePacket { recipes: recipes.to_vec() };
            JavaRecipeBookRemoveTranslator.translate(&session, packet);
            session.take_sent::<UnlockedRecipesPacket>()
        };

        assert!(remove(&[]).is_empty() && remove(&[2, 3]).is_empty());
        for _ in 0..2 {
            assert_eq!(remove(&[1, 2])[0].unlocked_recipes, ["1_0", "1_1"]);
        }
        assert!(cache.has_java_recipe(1));
    }
}
