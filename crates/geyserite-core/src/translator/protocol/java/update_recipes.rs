//! Java update recipes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateRecipesTranslator.java
//!
//! Handles recipe definitions from the Java server.
//! Bedrock requires a CraftingDataPacket to be sent in order to craft anything.

use std::sync::atomic::Ordering;

use indexmap::{IndexMap, IndexSet};

use bedrock_protocol_rs::packet::{
    CraftingDataPacket, CraftingDataType, InventorySlotPacket, ItemData, ItemDescriptorWithCount,
    PotionMixData, RecipeData as BedrockRecipeData, RecipeUnlockingRequirement,
};
use geyserite_protocol_java::data::ItemStackTemplate;
pub use geyserite_protocol_java::packets::clientbound::ClientboundUpdateRecipesPacket;

use crate::inventory::recipe::{GeyserStonecutterData, SlotDisplay};
use crate::inventory::recipe_util::{from_item, RecipeBudget, CARTOGRAPHY_RECIPES};
use crate::inventory::trim_recipe::trim_data;
use crate::inventory::updater::container_id;
use crate::inventory::GeyserItemStack;
use crate::network::unhandled_packets::log_failure;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::registry::ItemMappings;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// Vanilla netherite upgrade recipes, used as a workaround on servers whose smithing table
/// doesn't send `minecraft:smithing_base`/`_template`/`_addition` item sets (pre-1.20 style).
///
/// Ported from `JavaUpdateRecipesTranslator.NETHERITE_UPGRADES`.
const NETHERITE_UPGRADES: &[&str] = &[
    "minecraft:netherite_sword",
    "minecraft:netherite_shovel",
    "minecraft:netherite_pickaxe",
    "minecraft:netherite_axe",
    "minecraft:netherite_hoe",
    "minecraft:netherite_helmet",
    "minecraft:netherite_chestplate",
    "minecraft:netherite_leggings",
    "minecraft:netherite_boots",
];

/// Vanilla has 382 stonecutter recipes and about 100 potion mixes. The server only sends numbers that
/// are multiplied with each other here.
const MAX_STONECUTTER_RECIPES: usize = 50_000;
const MAX_POTION_MIXES: usize = 10_000;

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
        let mut crafting_data_packet = CraftingDataPacket::new();

        // Finish-configuration sends the base recipes right before the first update, so they aren't
        // sent again then
        if session.clean_recipes_required() {
            crafting_data_packet.clean_recipes = true;
            crafting_data_packet.crafting_data.extend(CARTOGRAPHY_RECIPES.iter().cloned());

            // Java follows up with the full recipe book, where the same recipe may have a
            // different ID than before
            session.recipe_cache().clear_recipe_book();
            hide_crafting_grid(session);
        }

        // This update adds a dynamic set that can differ next time; the next packet must reset
        // the client's known recipes before replacing it.
        session.set_clean_recipes_required(true);

        // Check if using old smithing table (pre-1.20 style).
        let old_smithing_table =
            ["minecraft:smithing_base", "minecraft:smithing_template", "minecraft:smithing_addition"]
                .iter()
                .any(|set| !packet.item_sets.iter().any(|(key, _)| key == set));

        if old_smithing_table {
            add_smithing_transform_recipes(session, &mut crafting_data_packet, &mut net_id);
        } else {
            // BDS sends armor trim templates and materials before the CraftingDataPacket.
            session.send_packet(&trim_data(session));
        }

        tracing::debug!("Using old smithing table workaround? {}", old_smithing_table);
        session.set_old_smithing_table(old_smithing_table);
        crafting_data_packet.potion_mix_data = potion_mixes(session.item_mappings(), &packet.item_sets);

        // Group stonecutter recipes by the Java id of the input. Only the order of the ones with
        // the same input matters. Each output with its size, because it is kept once for every input.
        let mut raw_stonecutter_data: IndexMap<i32, Vec<(&ItemStackTemplate, usize)>> = IndexMap::new();
        let mut left = MAX_STONECUTTER_RECIPES;
        let mut budget = RecipeBudget::default();
        let registries = session.java_registries();
        for recipe in &packet.stonecutter_recipes {
            // Hardcoding the heck out of this until we see different examples of how this works.
            let SlotDisplay::ItemStack(output) = &recipe.result else {
                log_failure(session, "ClientboundUpdateRecipesPacket", format_args!("Weird output: {recipe:?}"));
                continue;
            };
            let size = recipe.result.written_len();
            let ingredients = registries.holders(JavaRegistries::ITEM, &recipe.input);
            budget.skip(ingredients.len().saturating_sub(left));
            for &ingredient in ingredients.iter().take(left) {
                raw_stonecutter_data.entry(ingredient).or_default().push((output, size));
                left -= 1;
            }
        }

        let first_stonecutter_net_id = net_id;
        let mut stonecutter_recipes = Vec::new();
        let mut waiting: usize = raw_stonecutter_data.values().map(Vec::len).sum();
        'recipes: for (java_input, outputs) in raw_stonecutter_data {
            let descriptor = from_item(session, java_input);
            if descriptor.is_empty() {
                // Modded?
                waiting -= outputs.len();
                continue;
            }
            let mut button_id = 0;
            for (java_output, size) in outputs {
                if !budget.translate_item() {
                    budget.skip(waiting);
                    break 'recipes;
                }
                waiting -= 1;
                let output = ItemTranslator::translate_to_bedrock(
                    session,
                    &GeyserItemStack::from_template(java_output),
                );
                if output.is_empty() {
                    // Probably modded items
                    continue;
                }

                // We need to register stonecutting recipes, so they show up on Bedrock. They are
                // in the order of the server, which is the one of the buttons.
                let mut shapeless = BedrockRecipeData::shapeless(
                    vec![descriptor.clone()],
                    vec![output.to_item_data()],
                    uuid::Uuid::new_v4(),
                );
                shapeless.recipe_id = format!("stonecutter_{java_input}_{button_id}");
                shapeless.tag = "stonecutter".to_string();
                shapeless.net_id = net_id as u32;
                shapeless.requirement = RecipeUnlockingRequirement::invalid();
                if !budget.take(std::slice::from_ref(&shapeless), size) {
                    budget.skip(waiting);
                    break 'recipes;
                }
                crafting_data_packet.crafting_data.push(shapeless);

                // Save the button to press and the output for when it is crafted. Stonecutter
                // recipes are not (un)locked on Bedrock, so their identifiers aren't needed.
                let recipe = GeyserStonecutterData { button_id, output: java_output.clone() };
                stonecutter_recipes.push(recipe);
                net_id += 1;
                button_id += 1;
            }
        }

        budget.log_skipped();
        session.send_packet(&crafting_data_packet);
        session.recipe_cache().set_stonecutter_recipes(first_stonecutter_net_id, &stonecutter_recipes);
        session.set_last_recipe_net_id(net_id);
    }
}

/// The client's crafting grid keeps the recipe of the result it shows, which clearing the recipes
/// frees, and it uses that recipe again on its next change. So the grid is empty until the recipe
/// book has sent the recipes again.
fn hide_crafting_grid(session: &GeyserSession) {
    let grid_size = session.current_inventory().map_or(-1, |holder| holder.slots().grid_size());
    if grid_size == -1 {
        return;
    }
    let offset = if grid_size == 4 { 28 } else { 32 };
    for slot in offset..offset + grid_size {
        session.send_packet(&InventorySlotPacket::new(container_id::UI, slot as u32, ItemData::air()));
    }
    session.inventory_state().crafting_grid_hidden.store(true, Ordering::Relaxed);
}

/// What the client can put into a brewing stand: every input with every reagent.
///
/// Ported from: `JavaUpdateRecipesTranslator.addPotionMixes`
fn potion_mixes(mappings: &ItemMappings, item_sets: &[(String, Vec<i32>)]) -> Vec<PotionMixData> {
    let set = |name| item_sets.iter().find(|(key, _)| key == name).map(|(_, items)| items);
    let (Some(inputs), Some(reagents)) =
        (set("minecraft:brewing_input"), set("minecraft:brewing_reagent"))
    else {
        return Vec::new();
    };
    // Bedrock demands an output, but Java doesn't give us one. The client doesn't display it
    // anywhere, so a simple potion will do
    let Some(output) = mappings.get_by_identifier("minecraft:potion") else {
        return Vec::new();
    };

    let items = |ids: &[i32]| -> Vec<_> {
        let ids: IndexSet<i32> = ids.iter().copied().collect();
        ids.into_iter().filter_map(|id| mappings.get_mapping(id)).collect()
    };
    let (inputs, reagents) = (items(inputs), items(reagents));
    if inputs.len() * reagents.len() > MAX_POTION_MIXES {
        tracing::debug!("{} times {} potion mixes are too many", inputs.len(), reagents.len());
    }
    inputs
        .into_iter()
        .flat_map(|input| reagents.iter().map(move |reagent| (input, *reagent)))
        .map(|(input, reagent)| PotionMixData {
            input_id: input.bedrock_runtime_id,
            input_meta: input.bedrock_data,
            reagent_id: reagent.bedrock_runtime_id,
            reagent_meta: reagent.bedrock_data,
            output_id: output.bedrock_runtime_id,
            output_meta: output.bedrock_data,
        })
        .take(MAX_POTION_MIXES)
        .collect()
}

/// Add the vanilla netherite upgrade smithing recipes (pre-1.20 smithing table workaround).
///
/// Ported from `JavaUpdateRecipesTranslator.addSmithingTransformRecipes`.
fn add_smithing_transform_recipes(
    session: &GeyserSession,
    crafting_data_packet: &mut CraftingDataPacket,
    net_id: &mut i32,
) {
    let template = descriptor_from_identifier(session, "minecraft:netherite_upgrade_smithing_template");

    for identifier in NETHERITE_UPGRADES {
        let diamond_identifier = identifier.replacen("netherite", "diamond", 1);
        let base = descriptor_from_identifier(session, &diamond_identifier);
        let addition = descriptor_from_identifier(session, "minecraft:netherite_ingot");
        let Some(result_mapping) = session.item_mappings().get_by_identifier(identifier) else {
            tracing::debug!("Unable to find item with identifier {}", identifier);
            continue;
        };

        let mut recipe = BedrockRecipeData {
            recipe_type: CraftingDataType::SmithingTransform,
            recipe_id: format!("{}_smithing", identifier),
            tag: "smithing_table".to_string(),
            net_id: *net_id as u32,
            inputs: vec![template.clone(), base, addition],
            outputs: vec![ItemData::new(result_mapping.bedrock_runtime_id, 1, 0)],
            ..Default::default()
        };
        recipe.priority = 0;
        *net_id += 1;
        crafting_data_packet.crafting_data.push(recipe);
    }
}

/// Look up a Java item identifier and build a `DefaultDescriptor` ingredient for it.
///
/// Ported from `JavaUpdateRecipesTranslator.getDescriptorFromId`.
fn descriptor_from_identifier(session: &GeyserSession, identifier: &str) -> ItemDescriptorWithCount {
    match session.item_mappings().get_by_identifier(identifier) {
        Some(mapping) => from_item(session, mapping.java_id),
        None => {
            tracing::debug!("Unable to find item with identifier {identifier}");
            ItemDescriptorWithCount::empty()
        }
    }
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
    use geyserite_protocol_java::packets::clientbound::StonecutterRecipeEntry;

    use geyserite_protocol_java::packets::clientbound::HolderSet;
    use super::*;
    use crate::inventory::recipe::RecipeDisplayData;
    use crate::inventory::recipe_cache::StoredRecipe;
    use crate::inventory::{GeyserShapelessRecipe, InventoryHolderRef, RecipeData};
    use crate::translator::protocol::java::recipe_book_add::{
        ClientboundRecipeBookAddPacket, JavaRecipeBookAddTranslator,
    };

    #[tokio::test]
    async fn the_stonecutter_gives_the_item_with_its_components() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let mut data_components = geyserite_protocol_java::data::DataComponents::new();
        // As it is read from what a server sends
        data_components.set_custom_name(r#""Fancy""#.to_string());
        let output = |name, count, data_components| StonecutterRecipeEntry {
            input: HolderSet::Direct(vec![id("minecraft:stone")]),
            result: SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: id(name),
                count,
                data_components,
            }),
        };
        let first = session.last_recipe_net_id();
        let packet = || ClientboundUpdateRecipesPacket {
            item_sets: Vec::new(),
            stonecutter_recipes: vec![
                output("minecraft:stone_slab", 2, Default::default()),
                output("minecraft:stone_bricks", 1, data_components.clone()),
            ],
        };
        JavaUpdateRecipesTranslator.translate(&session, packet());

        // After the upgrades of the old smithing table
        let first = first + NETHERITE_UPGRADES.len() as i32;
        let cache = session.recipe_cache();
        let slab = cache.stonecutter_recipe(first).unwrap();
        assert_eq!((slab.button_id, slab.output.count), (0, 2));
        let bricks = cache.stonecutter_recipe(first + 1).unwrap();
        assert_eq!(bricks.button_id, 1);
        assert_eq!(bricks.output.data_components, data_components);

        // The next update takes the place of this one
        JavaUpdateRecipesTranslator.translate(&session, packet());
        assert!(cache.stonecutter_recipe(first).is_none());
    }

    /// A client without the blocks of 26.70 sees others, but the server still gets the button of the real ones
    #[tokio::test]
    async fn the_stonecutter_of_old_clients_shows_blocks_that_they_have() {
        use bedrock_protocol_rs::packet::{ItemComponentPacket, ItemDescriptor};

        const NEWEST: [&str; 3] = ["snow_bricks", "snow_brick_slab", "calcite_slab"];
        const OLDER: [&str; 3] = ["quartz_bricks", "quartz_slab", "diorite_slab"];
        for (protocol, game_version, [bricks, brick_slab, calcite_slab]) in [
            (2168, "1.26.40", OLDER),
            (2168, "1.26.44", OLDER),
            (2169, "1.26.45", OLDER),
            (2193, "1.26.50", OLDER),
            (2225, "1.26.60", OLDER),
            (2259, "1.26.70", NEWEST),
        ] {
            let session = GeyserSession::for_test_with(protocol, game_version).await;
            session.connect();
            let items = session.take_sent::<ItemComponentPacket>().remove(0).items;
            session.sent_packets.lock().clear();

            let id = |name: &str| session.item_mappings().get_by_identifier(&format!("minecraft:{name}")).unwrap().java_id;
            let recipe = |input: &str, output: &str| StonecutterRecipeEntry {
                input: HolderSet::Direct(vec![id(input)]),
                result: SlotDisplay::ItemStack(ItemStackTemplate {
                    item_id: id(output),
                    count: 2,
                    data_components: Default::default(),
                }),
            };
            let stonecutter_recipes = vec![recipe("snow_bricks", "snow_brick_slab"), recipe("calcite", "calcite_slab")];
            let packet = ClientboundUpdateRecipesPacket { item_sets: Vec::new(), stonecutter_recipes };
            JavaUpdateRecipesTranslator.translate(&session, packet);

            let recipes = session.take_sent::<CraftingDataPacket>().remove(0).crafting_data;
            let recipes: Vec<_> = recipes.iter().filter(|recipe| recipe.tag == "stonecutter").collect();
            let shown = recipes.iter().map(|recipe| {
                let ItemDescriptor::Default { identifier: Some(input), .. } = &recipe.inputs[0].descriptor else {
                    panic!("{game_version} {recipe:?}")
                };
                let output = i16::try_from(recipe.outputs[0].runtime_id).unwrap();
                let output = &items.iter().find(|item| item.runtime_id == output).unwrap().identifier;
                [input, output].map(|name| name.trim_start_matches("minecraft:"))
            });
            assert_eq!(shown.collect::<Vec<_>>(), [[bricks, brick_slab], ["calcite", calcite_slab]], "{game_version}");
            for (recipe, output) in recipes.iter().zip(["snow_brick_slab", "calcite_slab"]) {
                let kept = session.recipe_cache().stonecutter_recipe(recipe.net_id as i32).unwrap();
                assert_eq!((kept.button_id, kept.output.item_id), (0, id(output)), "{game_version}");
            }
        }
    }

    /// The client doesn't get the data of a plugin, but it is kept for every item that goes in
    #[tokio::test]
    async fn a_large_result_costs_as_often_as_it_is_kept() {
        use crate::util::nbt_map::Compound;
        use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let mut data_components = geyserite_protocol_java::data::DataComponents::new();
        let data = Compound::from_iter([("a".to_string(), nbtx::Value::ByteArray(vec![7; 50_000]))]);
        data_components.put(DataComponentType::CustomData, DataComponentValue::Nbt((&nbtx::Value::Compound(data)).into()));
        let recipe = StonecutterRecipeEntry {
            input: HolderSet::Direct((1..=1000).collect()),
            result: SlotDisplay::ItemStack(ItemStackTemplate { item_id: 1, count: 1, data_components }),
        };
        let first = session.last_recipe_net_id();
        let packet = ClientboundUpdateRecipesPacket { item_sets: Vec::new(), stonecutter_recipes: vec![recipe] };
        JavaUpdateRecipesTranslator.translate(&session, packet);
        let recipes = session.last_recipe_net_id() - first;
        assert!((200..400).contains(&recipes), "{recipes}");
    }

    #[tokio::test]
    async fn a_small_packet_does_not_become_gigabytes() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let translate = |item_sets, stonecutter_recipes| {
            let packet = ClientboundUpdateRecipesPacket { item_sets, stonecutter_recipes };
            JavaUpdateRecipesTranslator.translate(&session, packet);
            session.take_sent::<CraftingDataPacket>().remove(0)
        };
        let set = |name: &str, items: Vec<i32>| (format!("minecraft:brewing_{name}"), items);
        // The same items again are no other mix
        let repeated = vec![set("input", [1, 2].repeat(10_000)), set("reagent", [3, 4, 5].repeat(10_000))];
        assert_eq!(translate(repeated, Vec::new()).potion_mix_data.len(), 6);
        let many = vec![set("input", (1..1000).collect()), set("reagent", (1..1000).collect())];
        assert_eq!(translate(many, Vec::new()).potion_mix_data.len(), MAX_POTION_MIXES);

        let recipe = StonecutterRecipeEntry {
            input: HolderSet::Direct((1..=200).collect()),
            result: SlotDisplay::ItemStack(ItemStackTemplate { item_id: 1, count: 1, data_components: Default::default() }),
        };
        let first = session.last_recipe_net_id();
        let packet = ClientboundUpdateRecipesPacket { item_sets: Vec::new(), stonecutter_recipes: vec![recipe; 1000] };
        JavaUpdateRecipesTranslator.translate(&session, packet);
        let recipes = (session.last_recipe_net_id() - first) as usize;
        assert!((10_000..=MAX_STONECUTTER_RECIPES + 20).contains(&recipes), "{recipes}");
    }

    #[tokio::test]
    async fn a_recipe_update_empties_the_grid_until_the_recipes_are_back() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let grid = || {
            let slots = session.take_sent::<InventorySlotPacket>();
            slots.iter().map(|it| (it.slot, it.item.is_air())).collect::<Vec<_>>()
        };
        let update = || JavaUpdateRecipesTranslator.translate(
            &session,
            ClientboundUpdateRecipesPacket { item_sets: Vec::new(), stonecutter_recipes: Vec::new() },
        );
        let player = session.player_inventory();
        player.write().set_item(2, GeyserItemStack::new(id("minecraft:stone"), 1));
        session.set_current_inventory(Some(InventoryHolderRef::Player));
        let recipe = || GeyserShapelessRecipe::new(Vec::new(), SlotDisplay::Empty);
        let learn = |id| {
            let cache = session.recipe_cache();
            let display = RecipeDisplayData::Shapeless {
                ingredients: Vec::new(),
                result: SlotDisplay::Empty,
                crafting_station: SlotDisplay::Empty,
            };
            let mut recipes = cache.new_recipes(id);
            recipes.add(id, StoredRecipe::new(&display, 0), 0);
            cache.add_to_book(recipes);
            cache.learn(id, RecipeData::Shapeless(recipe()));
        };

        // The first update follows the base recipes, so nothing is forgotten
        session.set_clean_recipes_required(false);
        learn(20);
        update();
        assert!(session.recipe_cache().has_java_recipe(20));
        assert_eq!(grid(), []);
        session.take_sent::<CraftingDataPacket>();

        update();
        assert!(!session.recipe_cache().has_java_recipe(20));
        assert!(session.recipe_cache().crafting_recipes().next().is_none());
        assert_eq!(grid(), [(28, true), (29, true), (30, true), (31, true)]);
        let [packet] = session.take_sent::<CraftingDataPacket>().try_into().ok().unwrap();
        assert!(packet.clean_recipes);

        // The recipe book brings the grid back
        let book = |replace| ClientboundRecipeBookAddPacket { entries: Vec::new(), replace };
        JavaRecipeBookAddTranslator.translate(&session, book(true));
        assert_eq!(grid(), [(28, true), (29, false), (30, true), (31, true)]);
        JavaRecipeBookAddTranslator.translate(&session, book(true));
        assert_eq!(grid(), [], "only once");
    }

    #[test]
    fn everything_the_server_allows_goes_into_a_brewing_stand() {
        crate::registry::Registries::load();
        let mappings = crate::registry::ItemRegistries::get_mappings(
            crate::network::protocol::DEFAULT_BEDROCK_PROTOCOL,
        )
        .unwrap();
        let item = |name| mappings.get_by_identifier(name).unwrap();
        let set = |key: &str, names: &[&'static str]| {
            (key.to_string(), names.iter().map(|name| item(name).java_id).collect::<Vec<_>>())
        };
        let input = set("minecraft:brewing_input", &["minecraft:potion", "minecraft:glass_bottle"]);
        let reagent = set("minecraft:brewing_reagent", &["minecraft:sugar", "minecraft:nether_wart"]);

        assert!(potion_mixes(&mappings, std::slice::from_ref(&input)).is_empty());
        let mixes = potion_mixes(&mappings, &[input, reagent]);
        let ids: Vec<_> = mixes.iter().map(|it| (it.input_id, it.reagent_id, it.output_id)).collect();
        let id = |name| item(name).bedrock_runtime_id;
        let (potion, bottle) = (id("minecraft:potion"), id("minecraft:glass_bottle"));
        let (sugar, wart) = (id("minecraft:sugar"), id("minecraft:nether_wart"));
        assert_eq!(
            ids,
            [(potion, sugar, potion), (potion, wart, potion), (bottle, sugar, potion), (bottle, wart, potion)]
        );
    }

    #[test]
    fn test_netherite_upgrades_list_matches_diamond_replacement() {
        for identifier in NETHERITE_UPGRADES {
            assert!(identifier.starts_with("minecraft:netherite_"));
            let diamond = identifier.replacen("netherite", "diamond", 1);
            assert!(diamond.starts_with("minecraft:diamond_"));
        }
    }
}
