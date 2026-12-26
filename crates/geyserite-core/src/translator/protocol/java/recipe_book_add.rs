//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java

use std::sync::atomic::Ordering;

use bedrock_protocol_rs::packet::{CraftingDataPacket, UnlockedRecipesPacket};
use geyserite_protocol_java::packets::clientbound::RecipeDisplayData;
pub use geyserite_protocol_java::packets::ClientboundRecipeBookAddPacket;

use crate::inventory::recipe::{FurnaceRecipeType, GeyserSmithingRecipe, RecipeData};
use crate::inventory::recipe_cache::StoredRecipe;
use crate::session::GeyserSession;
use crate::translator::inventory::smithing;
use crate::translator::protocol::java::inventory::container_set_slot::{
    update_crafting_grid, update_smithing_table_output,
};
use crate::translator::PacketTranslator;

/// Translator for Java recipe book add packets
pub struct JavaRecipeBookAddTranslator;

impl PacketTranslator<ClientboundRecipeBookAddPacket> for JavaRecipeBookAddTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookAddPacket) {
        let cache = session.recipe_cache();
        let mut crafting_data = CraftingDataPacket::new();
        let mut unlocked_recipes: Vec<String> = Vec::new();
        let mut has_smithing_recipes = false;
        let mut budget = cache.book_budget().lock();
        let mut new = cache.new_recipes(session.last_recipe_net_id());

        let mut entries = packet.entries.into_iter();
        while let Some(entry) = entries.next() {
            if budget.is_used_up() {
                budget.skip(1 + entries.len());
                break;
            }
            // The server sends the whole book again after a reconfiguration
            if new.is_known(entry.id) {
                continue;
            }
            let (id, net_id) = (entry.id, new.next_net_id());
            let is_smithing = matches!(entry.display, RecipeDisplayData::Smithing { .. });
            let stored = StoredRecipe::new(&entry.display, entry.category);
            let recipes = if is_smithing {
                GeyserSmithingRecipe::from_display(entry.display)
                    .map(|recipe| recipe.as_recipe_data(session, id, net_id, &mut budget))
            } else {
                RecipeData::from_display(entry.display, FurnaceRecipeType::from_category(entry.category))
                    .map(|recipe| recipe.as_recipe_data(session, id, net_id, &mut budget))
            };
            let Some(recipes) = recipes else {
                tracing::debug!("Ignoring the recipe display of {id}");
                continue;
            };
            if !budget.take(&recipes, stored.size()) {
                continue;
            }
            new.add(id, stored, recipes.len());
            if is_smithing {
                // Smithing recipes can't be locked on Bedrock, so they aren't unlocked either
                has_smithing_recipes |= !recipes.is_empty();
            } else {
                unlocked_recipes.extend(recipes.iter().map(|recipe| recipe.recipe_id.clone()));
            }
            crafting_data.crafting_data.extend(recipes);
        }

        let next_net_id = new.next_net_id();
        cache.add_to_book(new);
        budget.log_skipped();
        drop(budget);

        // Sending an empty list here will crash the client as of 1.20.60
        if !unlocked_recipes.is_empty() {
            session.send_packet(&crafting_data);
            let unlocked = if packet.replace {
                UnlockedRecipesPacket::initial(unlocked_recipes)
            } else {
                UnlockedRecipesPacket::newly_unlocked(unlocked_recipes)
            };
            session.send_packet(&unlocked);
        } else if has_smithing_recipes {
            // Smithing recipes aren't unlocked on Bedrock, and Java sends each unlocked one in a
            // packet of its own
            session.send_packet(&crafting_data);
        }
        session.set_last_recipe_net_id(next_net_id);

        let grid_hidden = &session.inventory_state().crafting_grid_hidden;
        if let Some(holder) = session.current_inventory().filter(|_| packet.replace) {
            let grid_size = holder.slots().grid_size();
            if grid_size != -1 && grid_hidden.load(Ordering::Relaxed) {
                for slot in 1..=grid_size {
                    holder.update_slot(session, slot);
                }
            }
            // Recipes learned from a result aren't in the recipe book, so learn the open
            // inventory's result again
            let result = |slot| {
                let item = holder.item(session, slot);
                item.to_java(item.amount())
            };
            update_crafting_grid(session, &holder, 0, &result(0));
            if holder.is_smithing() {
                let output = result(smithing::OUTPUT);
                update_smithing_table_output(session, &holder, smithing::OUTPUT, &output);
            }
        }
        grid_hidden.store(false, Ordering::Relaxed);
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
    use geyserite_protocol_java::data::{DataComponents, HolderSet, ItemStackTemplate, PotionContents, ResourceKey};
    use geyserite_protocol_java::data::component::TrimPatternHolder;
    use geyserite_protocol_java::packets::clientbound::RecipeBookEntry;

    use super::*;
    use crate::inventory::potion::Potion;
    use crate::inventory::SlotDisplay;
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
        let first = session.last_recipe_net_id();
        JavaRecipeBookAddTranslator.translate(session, packet);
        let cache = session.recipe_cache();
        let net_id = first;
        match cache.crafting_recipes().next() {
            Some(recipe) => recipe.as_recipe_data(session, 7, net_id, &mut Default::default()),
            None => cache.smithing_recipes().flat_map(|it| it.as_recipe_data(session, 7, net_id, &mut Default::default())).collect(),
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
        assert_eq!(session.recipe_cache().bedrock_ids(&[7]), ["7_0"]);

        // The result is still the item of Java when the recipe is crafted
        let recipe = session.recipe_cache().crafting_recipe(recipes[0].net_id as i32).unwrap();
        assert_eq!(*recipe.result(), arrow);
    }

    fn smithing(items: [Vec<SlotDisplay>; 3], result: SlotDisplay) -> RecipeDisplayData {
        let [template, base, addition] = items.map(SlotDisplay::Composite);
        RecipeDisplayData::Smithing { template, base, addition, result, crafting_station: SlotDisplay::Empty }
    }

    #[tokio::test]
    async fn a_smithing_recipe_does_not_become_millions() {
        let session = session().await;
        let result = item(&session, "netherite_sword");
        let many = || (1..=15).map(SlotDisplay::Item).collect::<Vec<_>>();
        // Java has no limit, so all of them are there
        assert_eq!(add(&session, smithing([many(), many(), many()], result.clone())).len(), 15 * 15 * 15);
        session.recipe_cache().clear_recipe_book();
        let more = || (1..=200).map(SlotDisplay::Item).collect::<Vec<_>>();
        let recipes = add(&session, smithing([more(), more(), more()], result.clone())).len();
        assert!((5_000..10_000).contains(&recipes), "{recipes}");

        // The same items again are no other recipe
        session.recipe_cache().clear_recipe_book();
        let same = || vec![item(&session, "stone"); 20];
        assert_eq!(add(&session, smithing([same(), same(), vec![item(&session, "dirt"), item(&session, "stone")]], result)).len(), 2);
    }

    #[tokio::test]
    async fn a_recipe_has_an_end() {
        let session = session().await;
        let result = item(&session, "stone");
        let many = || SlotDisplay::Composite((1..=1000).map(SlotDisplay::Item).collect());
        // Each ingredient is a few bytes for the server, as a tag or as a list
        let recipes = add(&session, shapeless(vec![many(); 9], result.clone()));
        assert!((500..=1000).contains(&recipes.len()), "{}", recipes.len());
        session.recipe_cache().clear_recipe_book();
        assert!(add(&session, shapeless(vec![many(); 1000], result)).is_empty());
    }

    /// Many packets with recipes that all take the most they can
    #[tokio::test]
    async fn the_recipe_book_has_an_end() {
        let session = session().await;
        let many = SlotDisplay::Composite((1..=1000).map(SlotDisplay::Item).collect());
        let learn = |ids: std::ops::Range<i32>| {
            let entry = |id| RecipeBookEntry {
                id,
                display: shapeless(vec![many.clone(); 9], item(&session, "stone")),
                group: None,
                category: 0,
                crafting_requirements: None,
                notify: false,
                highlight: false,
            };
            let packet = ClientboundRecipeBookAddPacket { entries: ids.map(entry).collect(), replace: false };
            JavaRecipeBookAddTranslator.translate(&session, packet);
            // Too many to read them again
            session.sent_packets.lock().clear();
            session.last_recipe_net_id()
        };
        let first = session.last_recipe_net_id();
        let full = learn(0..60);
        assert!((5_000..20_000).contains(&(full - first)), "{full}");
        assert_eq!(learn(60..70), full);
        // The server sends another book
        session.recipe_cache().clear_recipe_book();
        assert!(learn(0..1) > full);
    }

    /// What is left out has to cost something as well, because a packet has room for more than 100,000 of
    /// these, and other players wait for the same thread
    #[tokio::test]
    async fn recipes_that_are_left_out_end_as_well() {
        let session = session().await;
        // Too many items to become a recipe
        let many = SlotDisplay::Composite(vec![SlotDisplay::Item(1); 10_000]);
        let entry = |id| RecipeBookEntry {
            id,
            display: shapeless(vec![many.clone(); 3], item(&session, "stone")),
            group: None,
            category: 0,
            crafting_requirements: None,
            notify: false,
            highlight: false,
        };
        let entries: Vec<_> = (0..1000).map(entry).collect();
        JavaRecipeBookAddTranslator.translate(&session, ClientboundRecipeBookAddPacket { entries, replace: false });
        let budget = session.recipe_cache().book_budget().lock();
        assert!(budget.is_used_up(), "{budget:?}");
    }

    /// Only the item is large, the packet has it once
    #[tokio::test]
    async fn a_large_item_with_any_potion_costs_as_often_as_it_is_translated() {
        let session = session().await;
        let mut components = DataComponents::new();
        components.set_custom_name("a".repeat(1024 * 1024));
        let potions = SlotDisplay::WithAnyPotion(Box::new(stack(&session, "potion", 1, components)));
        assert!(add(&session, shapeless(vec![potions], item(&session, "tipped_arrow"))).is_empty());
        assert!(session.recipe_cache().book_budget().lock().is_used_up());
    }

    /// Its bytes are few, but it can't be kept as bytes
    #[tokio::test]
    async fn what_is_kept_as_it_is_costs_its_memory() {
        let session = session().await;
        let mut components = DataComponents::new();
        components.set_potion_contents(PotionContents { custom_color: -5, ..PotionContents::new(3) });
        let mut slots = vec![SlotDisplay::Empty; 100_000];
        slots.push(stack(&session, "potion", 1, components));
        for id in 0..10 {
            let entry = RecipeBookEntry {
                id,
                display: shapeless(vec![SlotDisplay::Composite(slots.clone())], item(&session, "stone")),
                group: None,
                category: 0,
                crafting_requirements: None,
                notify: false,
                highlight: false,
            };
            let packet = ClientboundRecipeBookAddPacket { entries: vec![entry], replace: false };
            JavaRecipeBookAddTranslator.translate(&session, packet);
        }
        assert!(session.recipe_cache().book_budget().lock().is_used_up());
        let known = (0..10).filter(|id| session.recipe_cache().has_java_recipe(*id)).count();
        assert!(known <= 2, "{known}");
    }

    /// As many as in vanilla, but each with the most ingredients, so the real ones need less
    #[tokio::test]
    async fn all_recipes_of_vanilla_have_room() {
        let session = session().await;
        let entry = |id: i32| RecipeBookEntry {
            id,
            display: RecipeDisplayData::Shaped {
                width: 3,
                height: 3,
                ingredients: (0..9).map(|slot| SlotDisplay::Item(1 + (id + slot) % 1000)).collect(),
                result: stack(&session, "stone", 1, DataComponents::new()),
                crafting_station: SlotDisplay::Empty,
            },
            group: None,
            category: 0,
            crafting_requirements: None,
            notify: false,
            highlight: false,
        };
        let packet = ClientboundRecipeBookAddPacket { entries: (0..1369).map(entry).collect(), replace: true };
        JavaRecipeBookAddTranslator.translate(&session, packet);
        let used = session.recipe_cache().book_budget().lock().used();
        assert!((0.1..0.4).contains(&used), "{used}");

        // Those of a large modpack have it as well
        let packet = ClientboundRecipeBookAddPacket { entries: (1369..5000).map(entry).collect(), replace: false };
        JavaRecipeBookAddTranslator.translate(&session, packet);
        assert!((0..5000).all(|id| !session.recipe_cache().bedrock_ids(&[id]).is_empty()));
    }

    /// The client gets no item of a recipe that its version doesn't have
    #[tokio::test]
    async fn old_clients_get_recipes_with_items_that_they_have() {
        use bedrock_protocol_rs::packet::{ItemComponentPacket, ItemData};

        /// For every version what is new, and what the client gets instead
        type Replaced = &'static [(&'static str, &'static str)];
        const NONE: Replaced = &[("snow_bricks", "snow_bricks"), ("ice_ball", "ice_ball"), ("pink_wool_slab", "pink_wool_slab")];
        const TWENTY_SIX_SIXTY: Replaced =
            &[("snow_bricks", "quartz_bricks"), ("ice_ball", "snowball"), ("icicle", "icicle")];
        const TWENTY_SIX_FIFTY: Replaced =
            &[("snow_bricks", "quartz_bricks"), ("icicle", "pointed_dripstone"), ("pink_wool_slab", "pink_wool_slab")];
        const TWENTY_SIX_FORTY: Replaced = &[
            ("snow_bricks", "quartz_bricks"),
            ("icicle", "pointed_dripstone"),
            ("pink_wool_slab", "granite_slab"),
            ("red_cushion", "red_carpet"),
            ("poplar_planks", "pale_oak_planks"),
        ];
        for (protocol, game_version, replaced) in [
            (2168, "1.26.40", TWENTY_SIX_FORTY),
            (2168, "1.26.44", TWENTY_SIX_FORTY),
            (2169, "1.26.45", TWENTY_SIX_FORTY),
            (2193, "1.26.50", TWENTY_SIX_FIFTY),
            (2225, "1.26.60", TWENTY_SIX_SIXTY),
            (2259, "1.26.70", NONE),
        ] {
            let session = GeyserSession::for_test_with(protocol, game_version).await;
            session.connect();
            let items = session.take_sent::<ItemComponentPacket>().remove(0).items;
            let names: std::collections::HashMap<_, _> =
                items.into_iter().map(|item| (i32::from(item.runtime_id), item.identifier)).collect();
            let blocks = session.block_mappings().unwrap();
            session.sent_packets.lock().clear();

            // Every item, made out of itself and a stick
            let java_items: Vec<_> = session.item_mappings().iter().filter(|item| item.java_id != 0).collect();
            let entries = java_items.iter().map(|java_item| RecipeBookEntry {
                id: java_item.java_id,
                display: shapeless(
                    vec![SlotDisplay::Item(java_item.java_id), item(&session, "stick")],
                    SlotDisplay::Item(java_item.java_id),
                ),
                group: None,
                category: 0,
                crafting_requirements: None,
                notify: false,
                highlight: false,
            });
            let packet = ClientboundRecipeBookAddPacket { entries: entries.collect(), replace: true };
            JavaRecipeBookAddTranslator.translate(&session, packet);
            let recipes = session.take_sent::<CraftingDataPacket>().remove(0).crafting_data;
            let unlocked = session.take_sent::<UnlockedRecipesPacket>().remove(0);
            assert_eq!((recipes.len(), unlocked.unlocked_recipes.len()), (java_items.len(), java_items.len()), "{game_version}");

            let name_of = |output: &ItemData| match output.runtime_id {
                // In a stack air has always this number
                0 => Some("minecraft:air"),
                id => names.get(&id).map(String::as_str),
            };
            let (mut different, mut nothing) = (Vec::new(), Vec::new());
            for (java_item, recipe) in java_items.iter().zip(&recipes) {
                let why = format!("{game_version} {}", java_item.java_identifier);
                let [output] = &recipe.outputs[..] else { panic!("{why} {recipe:?}") };
                let name = name_of(output).unwrap_or_else(|| panic!("{why} isn't in the game: {output:?}"));
                let [(input, _), stick] = identifiers(&recipe.inputs)[..] else { panic!("{why} {recipe:?}") };
                assert_eq!(stick, ("minecraft:stick", 0), "{why}");
                assert!(names.values().any(|name| name == input), "{why} isn't in the game: {input:?}");
                if input != name {
                    different.push([java_item.java_identifier, input, name]);
                }
                if name == "minecraft:air" {
                    nothing.push(java_item.java_identifier);
                }
                assert!(blocks.block(output.block_runtime_id).is_some(), "{why} {output:?}");
            }
            // Its level is in the item, but not in the ingredient, as in Java
            let light = ["minecraft:light", "minecraft:light_block", "minecraft:light_block_15"];
            assert_eq!(different, [light], "{game_version}");
            // It becomes frosted ice, which is no item in Java. So it is air for the client, there as well.
            let brittle_ice = ["minecraft:brittle_ice"];
            assert_eq!(nothing, brittle_ice[..if protocol < 2259 { 1 } else { 0 }], "{game_version}");
            for (new, shown) in replaced {
                let new = id(&session, new);
                let index = java_items.iter().position(|item| item.java_id == new).unwrap();
                let output = &recipes[index].outputs[0];
                assert_eq!(name_of(output), Some(&*format!("minecraft:{shown}")), "{game_version}");
                if output.block_runtime_id != 0 {
                    let block = blocks.block(output.block_runtime_id).unwrap();
                    assert_eq!(block.identifier, format!("minecraft:{shown}"), "{game_version}");
                }
            }
        }
    }

    /// The writer of Java leaves out a negative color, but a server can send one
    #[tokio::test]
    async fn an_ingredient_is_the_same_as_the_server_sent_it() {
        let session = session().await;
        let mut components = DataComponents::new();
        components.set_potion_contents(PotionContents { custom_color: -5, ..PotionContents::new(3) });
        let potion = stack(&session, "potion", 1, components);
        add(&session, shapeless(vec![potion.clone()], item(&session, "stone")));
        let recipe = session.recipe_cache().crafting_recipes().next().unwrap();
        let RecipeData::Shapeless(recipe) = &*recipe else { panic!("it has no shape") };
        assert_eq!(recipe.ingredients, [potion]);
    }

    /// The client gets nothing for them, but they would be kept
    #[tokio::test]
    async fn large_recipes_for_nothing_have_an_end() {
        let session = session().await;
        let mut name = DataComponents::new();
        // As it is after it was read. A text can't be longer than 65,535 bytes.
        name.set_custom_name(format!("\"{}\"", "a".repeat(64_000)));
        let entry = |id| RecipeBookEntry {
            id,
            display: shapeless(vec![stack(&session, "stone", 1, name.clone()); 16], SlotDisplay::Empty),
            group: None,
            category: 0,
            crafting_requirements: None,
            notify: false,
            highlight: false,
        };
        for id in 0..40 {
            let packet = ClientboundRecipeBookAddPacket { entries: vec![entry(id)], replace: false };
            JavaRecipeBookAddTranslator.translate(&session, packet);
        }
        let known = (0..40).filter(|id| session.recipe_cache().has_java_recipe(*id)).count();
        assert!((13..=16).contains(&known), "{known}");
    }

    #[tokio::test]
    async fn any_potion_becomes_a_recipe_for_each() {
        let session = session().await;
        let potions = SlotDisplay::WithAnyPotion(Box::new(item(&session, "lingering_potion")));
        let first = session.last_recipe_net_id();
        let recipes = add(&session, shapeless(vec![potions], item(&session, "tipped_arrow")));
        assert_eq!(recipes.len(), Potion::VALUES.len());
        assert_eq!(session.last_recipe_net_id(), first + recipes.len() as i32);
        assert_eq!(session.recipe_cache().bedrock_ids(&[7]).len(), recipes.len());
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
        // It can't be unlocked, but isn't added a second time
        assert!(session.recipe_cache().has_java_recipe(7));
        assert!(session.recipe_cache().bedrock_ids(&[7]).is_empty());
        assert_eq!(session.take_sent::<CraftingDataPacket>().len(), 1);
        assert!(session.take_sent::<UnlockedRecipesPacket>().is_empty());
    }

    #[tokio::test]
    async fn trims_are_recipes_without_a_result() {
        let session = session().await;
        let first = session.last_recipe_net_id();
        let recipes = add(
            &session,
            RecipeDisplayData::Smithing {
                template: item(&session, "coast_armor_trim_smithing_template"),
                base: item(&session, "iron_helmet"),
                addition: SlotDisplay::Composite(vec![item(&session, "quartz"), item(&session, "iron_ingot")]),
                result: SlotDisplay::SmithingTrim {
                    base: Box::new(SlotDisplay::Empty),
                    material: Box::new(SlotDisplay::Empty),
                    pattern: TrimPatternHolder::RegistryId(0),
                },
                crafting_station: SlotDisplay::Empty,
            },
        );
        assert_eq!(recipes.len(), 2);
        assert!(recipes.iter().all(|it| it.recipe_type == CraftingDataType::SmithingTrim));
        assert!(recipes.iter().all(|it| it.outputs.is_empty()));
        assert_eq!(session.last_recipe_net_id(), first + 2);
        assert_eq!(session.take_sent::<CraftingDataPacket>().len(), 1);
    }

    #[tokio::test]
    async fn a_recipe_without_a_result_is_remembered_but_not_sent() {
        let session = session().await;
        let recipes = add(&session, shapeless(vec![item(&session, "stick")], SlotDisplay::Empty));
        assert!(recipes.is_empty());
        assert!(session.recipe_cache().has_java_recipe(7));
    }
}
