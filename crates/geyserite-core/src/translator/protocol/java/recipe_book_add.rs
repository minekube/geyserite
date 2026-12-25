//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{CraftingDataPacket, UnlockedRecipesPacket};
use geyserite_protocol_java::packets::clientbound::RecipeDisplayData;
pub use geyserite_protocol_java::packets::ClientboundRecipeBookAddPacket;

use crate::inventory::recipe::{
    FurnaceRecipeType, GeyserShapedRecipe, GeyserShapelessRecipe, GeyserSmithingRecipe, RecipeData,
    SlotDisplay,
};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// First Bedrock protocol that wants furnace recipes, as shapeless ones. It crashes without any.
const BEDROCK_26_20_PROTOCOL: i32 = 975;

/// Translator for Java recipe book add packets
pub struct JavaRecipeBookAddTranslator;

impl PacketTranslator<ClientboundRecipeBookAddPacket> for JavaRecipeBookAddTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookAddPacket) {
        let cache = session.recipe_cache();
        let mut net_id = session.last_recipe_net_id();
        let mut crafting_data = CraftingDataPacket::new();
        let mut unlocked_recipes: Vec<String> = Vec::new();

        for entry in packet.entries {
            // The server sends the whole book again after a reconfiguration
            if cache.has_java_recipe(entry.id) {
                continue;
            }
            let recipe = match entry.display {
                RecipeDisplayData::Shaped { width, height, ingredients, result, .. } => {
                    RecipeData::Shaped(GeyserShapedRecipe::new(
                        entry.id,
                        net_id,
                        width,
                        height,
                        ingredients,
                        result,
                    ))
                }
                RecipeDisplayData::Shapeless { ingredients, result, .. } => {
                    let recipe = GeyserShapelessRecipe::new(entry.id, net_id, ingredients, result);
                    RecipeData::Shapeless(recipe)
                }
                RecipeDisplayData::Furnace { ingredient, result, .. }
                    if session.protocol_version() >= BEDROCK_26_20_PROTOCOL =>
                {
                    RecipeData::Shapeless(GeyserShapelessRecipe::new_with_tag(
                        entry.id,
                        net_id,
                        vec![ingredient],
                        result,
                        FurnaceRecipeType::from_category(entry.category).tag(),
                    ))
                }
                // Bedrock already knows about trims from the TrimDataPacket
                RecipeDisplayData::Smithing { result: SlotDisplay::SmithingTrim { .. }, .. } => {
                    continue;
                }
                RecipeDisplayData::Smithing { template, base, addition, result, .. } => {
                    let recipe = GeyserSmithingRecipe::new(
                        entry.id, net_id, template, base, addition, result,
                    );
                    let recipes = recipe.as_recipe_data(session);
                    net_id += recipes.len() as i32;
                    crafting_data.crafting_data.extend(recipes);
                    cache.add_smithing_recipe(recipe);
                    continue;
                }
                RecipeDisplayData::Furnace { .. } | RecipeDisplayData::Stonecutter { .. } => {
                    tracing::debug!("Ignoring the recipe display of {}", entry.id);
                    continue;
                }
            };

            let recipe = Arc::new(recipe);
            let recipes = recipe.as_recipe_data(session);
            let mut bedrock_ids = Vec::with_capacity(recipes.len());
            for data in recipes {
                bedrock_ids.push(data.recipe_id.clone());
                crafting_data.crafting_data.push(data);
                cache.add_crafting_recipe(net_id, recipe.clone());
                net_id += 1;
            }
            unlocked_recipes.extend(bedrock_ids.iter().cloned());
            cache.set_java_to_bedrock_mapping(entry.id, bedrock_ids);
        }

        // Sending an empty list here will crash the client as of 1.20.60
        if !unlocked_recipes.is_empty() {
            session.send_packet(&crafting_data);
            let unlocked = if packet.replace {
                UnlockedRecipesPacket::initial(unlocked_recipes)
            } else {
                UnlockedRecipesPacket::newly_unlocked(unlocked_recipes)
            };
            session.send_packet(&unlocked);
        }
        session.set_last_recipe_net_id(net_id);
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
    use bedrock_protocol_rs::packet::{CraftingDataType, ItemDescriptor, ItemDescriptorWithCount};
    use geyserite_protocol_java::data::{DataComponents, HolderSet, ItemStackTemplate, ResourceKey};
    use geyserite_protocol_java::packets::clientbound::RecipeBookEntry;

    use super::*;
    use crate::inventory::potion::Potion;
    use crate::registry::java::JavaRegistries;

    async fn session() -> GeyserSession {
        crate::registry::Registries::load();
        GeyserSession::for_test().await
    }

    fn id(session: &GeyserSession, name: &str) -> i32 {
        let name = format!("minecraft:{name}");
        session.item_mappings().get_by_identifier(&name).unwrap().java_id
    }

    fn item(session: &GeyserSession, name: &str) -> SlotDisplay {
        SlotDisplay::Item(id(session, name))
    }

    fn stack(session: &GeyserSession, name: &str, count: i32, data_components: DataComponents) -> SlotDisplay {
        SlotDisplay::ItemStack(ItemStackTemplate { item_id: id(session, name), count, data_components })
    }

    /// Adds the display as recipe 7, and returns its recipes for Bedrock
    fn add(
        session: &GeyserSession,
        display: RecipeDisplayData,
    ) -> Vec<bedrock_protocol_rs::packet::RecipeData> {
        let packet = ClientboundRecipeBookAddPacket {
            entries: vec![RecipeBookEntry {
                id: 7,
                display,
                group: None,
                category: 9,
                crafting_requirements: None,
                notify: false,
                highlight: false,
            }],
            replace: false,
        };
        JavaRecipeBookAddTranslator.translate(session, packet);
        let cache = session.recipe_cache();
        match cache.crafting_recipes().first() {
            Some(recipe) => recipe.as_recipe_data(session),
            None => cache.smithing_recipes().iter().flat_map(|it| it.as_recipe_data(session)).collect(),
        }
    }

    fn shapeless(ingredients: Vec<SlotDisplay>, result: SlotDisplay) -> RecipeDisplayData {
        RecipeDisplayData::Shapeless { ingredients, result, crafting_station: SlotDisplay::Empty }
    }

    fn identifiers(inputs: &[ItemDescriptorWithCount]) -> Vec<(&str, i32)> {
        inputs
            .iter()
            .map(|input| match &input.descriptor {
                ItemDescriptor::Default { identifier: Some(it), aux_value, .. } => (it.as_str(), *aux_value),
                ItemDescriptor::ItemTag { item_tag } => (item_tag.as_str(), 0),
                _ => ("", 0),
            })
            .collect()
    }

    #[tokio::test]
    async fn potions_in_recipes_keep_their_contents() {
        let session = session().await;
        let mut poison = DataComponents::new();
        poison.set_potion_contents(Potion::Poison.to_component());
        let arrow = stack(&session, "tipped_arrow", 8, poison.clone());
        let recipes = add(
            &session,
            RecipeDisplayData::Shaped {
                width: 1,
                height: 2,
                ingredients: vec![
                    item(&session, "arrow"),
                    stack(&session, "lingering_potion", 1, poison),
                ],
                result: arrow.clone(),
                crafting_station: SlotDisplay::Empty,
            },
        );

        assert_eq!(recipes.len(), 1);
        let potion = i32::from(Potion::Poison.bedrock_id());
        assert_eq!(
            identifiers(&recipes[0].inputs),
            [("minecraft:arrow", 0), ("minecraft:lingering_potion", potion)]
        );
        let output = &recipes[0].outputs[0];
        assert_eq!((output.damage, output.count), (potion + 1, 8));
        assert!(recipes[0].assume_symmetry);
        assert_eq!(recipes[0].recipe_id, "7_0");
        assert_eq!(session.recipe_cache().get_bedrock_ids(7), ["7_0"]);

        // The result is still the item of Java when the recipe is crafted
        let recipe = session.recipe_cache().get_crafting_recipe(recipes[0].net_id as i32).unwrap();
        assert_eq!(*recipe.result(), arrow);
    }

    #[tokio::test]
    async fn any_potion_becomes_a_recipe_for_each() {
        let session = session().await;
        let potions = SlotDisplay::WithAnyPotion(Box::new(item(&session, "lingering_potion")));
        let first = session.last_recipe_net_id();
        let recipes = add(&session, shapeless(vec![potions], item(&session, "tipped_arrow")));
        assert_eq!(recipes.len(), Potion::VALUES.len());
        assert_eq!(session.last_recipe_net_id(), first + recipes.len() as i32);
        assert_eq!(session.recipe_cache().get_bedrock_ids(7).len(), recipes.len());
    }

    #[tokio::test]
    async fn a_dyed_item_takes_any_color_of_itself() {
        let session = session().await;
        let bundle = item(&session, "leather_boots");
        let dye = item(&session, "red_dye");
        let result = SlotDisplay::Dyed { dye: Box::new(dye.clone()), target: Box::new(bundle.clone()) };
        let recipes = add(&session, shapeless(vec![bundle, dye], result));
        assert_eq!(
            identifiers(&recipes[0].inputs),
            [("minecraft:leather_boots", 0), ("minecraft:red_dye", 0)]
        );
        // Tools and armor won't appear in the recipe book with NBT
        assert!(recipes[0].outputs[0].nbt_data.is_empty());
    }

    #[tokio::test]
    async fn an_item_tag_that_bedrock_has_as_well_stays_one_ingredient() {
        let session = session().await;
        // Poplar is newer than the tags of Bedrock that we have
        let planks: Vec<i32> = session
            .item_mappings()
            .iter()
            .filter(|it| it.java_identifier.ends_with("_planks"))
            .filter(|it| it.java_identifier != "minecraft:poplar_planks")
            .map(|it| it.java_id)
            .collect();
        assert!(planks.len() > 10);
        let tag = std::collections::HashMap::from([(ResourceKey::minecraft("planks"), planks)]);
        session
            .java_registry_cache()
            .load_tags(std::collections::HashMap::from([(ResourceKey::parse(JavaRegistries::ITEM.name), tag)]));

        let planks = SlotDisplay::Tag(HolderSet::Tag("minecraft:planks".to_string()));
        let remainder = SlotDisplay::WithRemainder {
            input: Box::new(item(&session, "milk_bucket")),
            remainder: Box::new(item(&session, "bucket")),
        };
        let recipes = add(&session, shapeless(vec![planks, remainder], item(&session, "stick")));
        assert_eq!(recipes.len(), 1);
        assert_eq!(
            identifiers(&recipes[0].inputs),
            [("minecraft:planks", 0), ("minecraft:milk_bucket", 0)]
        );
    }

    #[tokio::test]
    async fn furnace_recipes_are_made_for_their_station() {
        let session = session().await;
        let recipes = add(
            &session,
            RecipeDisplayData::Furnace {
                duration: 200,
                experience: 0.1,
                ingredient: item(&session, "beef"),
                fuel: SlotDisplay::AnyFuel,
                result: item(&session, "cooked_beef"),
                crafting_station: SlotDisplay::Empty,
            },
        );
        assert_eq!(recipes[0].tag, "smoker");
        assert_eq!(identifiers(&recipes[0].inputs), [("minecraft:beef", 0)]);
    }

    #[tokio::test]
    async fn smithing_accepts_every_base() {
        let session = session().await;
        let recipes = add(
            &session,
            RecipeDisplayData::Smithing {
                template: item(&session, "netherite_upgrade_smithing_template"),
                base: SlotDisplay::Composite(vec![
                    item(&session, "diamond_sword"),
                    item(&session, "iron_sword"),
                ]),
                addition: item(&session, "netherite_ingot"),
                result: item(&session, "netherite_sword"),
                crafting_station: SlotDisplay::Empty,
            },
        );
        assert_eq!(recipes.len(), 2);
        assert_eq!(recipes[0].recipe_type, CraftingDataType::SmithingTransform);
        assert_eq!(identifiers(&recipes[1].inputs)[1], ("minecraft:iron_sword", 0));
        // Not unlockable, so it isn't remembered as such
        assert!(!session.recipe_cache().has_java_recipe(7));
    }

    #[tokio::test]
    async fn a_recipe_without_a_result_is_remembered_but_not_sent() {
        let session = session().await;
        let recipes = add(&session, shapeless(vec![item(&session, "stick")], SlotDisplay::Empty));
        assert!(recipes.is_empty());
        assert!(session.recipe_cache().has_java_recipe(7));
    }
}
