//! Workstations: Java decides what comes out, and Bedrock takes it with requests of its own.

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    ContainerType, CraftingDataType, ItemDescriptor, ItemStackRequestAction, PlayerEnchantOptionsPacket, RecipeData,
    UpdateTradePacket,
};
use bedrock_protocol_rs::types::{ContainerSlotType as Type, ItemData};
use geyserite_test_harness::client::{own, result, Client, ClientState, EntityClick, Slot, CURSOR, RESULT};

use crate::live::{Live, GROUND};

const ANVIL: Slot = (Type::AnvilInput, 1);

pub async fn anvil(live: &Live) -> Result<()> {
    const X: i32 = 4000;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("experience set Steve 10 levels").await?;
    live.give(&steve, 0, "minecraft:diamond_sword").await?;
    steve.until("they have 10 levels", |state| levels(state) == 10.0).await?;
    live.open(&steve, X, "anvil", ContainerType::Anvil).await?;

    steve.move_stack(own(0), ANVIL).await?;
    // Clients since 1.20.80 only tell the name when they take the item
    take_renamed(&steve, "minecraft:diamond_sword", "Excalibur").await?;
    live.has(&steve, 0, "id:\"minecraft:diamond_sword\",components:{\"minecraft:custom_name\":\"Excalibur\"}").await?;
    steve.until("they paid a level", |state| levels(state) == 9.0).await?;

    // An item that already has a name keeps it
    live.open_again_with_all_items(&steve, X, ContainerType::Anvil).await?;
    ensure!(
        shown_name(&steve, own(0)).contains("Excalibur"),
        "the client sees the name {:?}",
        shown_name(&steve, own(0))
    );
    steve.move_stack(own(0), ANVIL).await?;
    steve.close_container().await?;
    // Whoever clicks with something else in the hand than the proxy knows has their click ignored, as in Java
    steve.until("they have the sword again", |state| state.has(own(0)).1 > 0).await?;
    live.has(&steve, 0, "components:{\"minecraft:custom_name\":\"Excalibur\"}").await?;
    ensure!(levels(&steve.state()) == 9.0, "a name that stays costs something");

    // No name at all gives the sword its own one back
    live.open_again_with_all_items(&steve, X, ContainerType::Anvil).await?;
    steve.move_stack(own(0), ANVIL).await?;
    take_renamed(&steve, "minecraft:diamond_sword", "").await?;
    live.has(&steve, 0, "id:\"minecraft:diamond_sword\"").await?;
    live.has_no_data("entity Steve Inventory[{Slot:0b}].components.\"minecraft:custom_name\"").await?;
    steve.until("they paid another level", |state| levels(state) == 8.0).await?;
    live.open_again_with_all_items(&steve, X, ContainerType::Anvil).await?;
    ensure!(shown_name(&steve, own(0)).is_empty(), "the client still sees the name {:?}", shown_name(&steve, own(0)));
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

/// The name of a written book is its title, until an anvil gives it another one.
pub async fn anvil_with_a_book(live: &Live) -> Result<()> {
    const X: i32 = 4100;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("experience set Steve 10 levels").await?;
    let book =
        "minecraft:written_book[minecraft:written_book_content={title:\"Diary\",author:\"Alex\",pages:[\"Hello\"]}]";
    live.give(&steve, 0, book).await?;
    live.open(&steve, X, "anvil", ContainerType::Anvil).await?;
    steve.move_stack(own(0), ANVIL).await?;
    let shown = shown_name(&steve, ANVIL);
    ensure!(shown.contains("Diary"), "the client sees the name {shown:?}");
    take_renamed(&steve, "minecraft:written_book", "Diary 2").await?;
    live.has(&steve, 0, "id:\"minecraft:written_book\",components:{\"minecraft:custom_name\":\"Diary 2\"}").await?;
    live.has_data("entity Steve Inventory[{Slot:0b}].components.\"minecraft:written_book_content\"{author:\"Alex\"}")
        .await?;
    steve.until("they paid a level", |state| levels(state) == 9.0).await?;
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

async fn take_renamed(steve: &Client, item: &str, name: &str) -> Result<()> {
    steve
        .order(|it| {
            it.text(name);
            let recipe = ItemStackRequestAction::CraftRecipeOptional { recipe_network_id: 0, filtered_string_index: 0 };
            it.craft(recipe, result(item, 1), 1, &[(ANVIL, 1)]);
            it.move_items(1, RESULT, own(0));
        })
        .await
}

pub async fn smithing(live: &Live) -> Result<()> {
    const X: i32 = 4200;
    const TEMPLATE: Slot = (Type::SmithingTableTemplate, 53);
    const INPUT: Slot = (Type::SmithingTableInput, 51);
    const MATERIAL: Slot = (Type::SmithingTableMaterial, 52);
    let ingredients = [(TEMPLATE, 1), (INPUT, 1), (MATERIAL, 1)];
    let steve = live.join_at("Steve", X, 0).await?;
    for (slot, item) in (0..).zip([
        "minecraft:netherite_upgrade_smithing_template",
        "minecraft:diamond_sword[minecraft:custom_name=\"Sharp\"]",
        "minecraft:netherite_ingot 3",
        "minecraft:coast_armor_trim_smithing_template 2",
        "minecraft:iron_chestplate",
        "minecraft:emerald 5",
    ]) {
        live.give(&steve, slot, item).await?;
    }
    live.open(&steve, X, "smithing_table", ContainerType::SmithingTable).await?;

    for (slot, place) in (0..).zip([TEMPLATE, INPUT, MATERIAL]) {
        steve.move_stack(own(slot), place).await?;
    }
    let upgrade = recipe(&steve, "an upgrade to a netherite sword", |state, it| {
        it.recipe_type == CraftingDataType::SmithingTransform && makes(state, it, "minecraft:netherite_sword")
    })?;
    steve
        .order(|it| {
            it.craft(crafts(&upgrade, 1), result("minecraft:netherite_sword", 1), 1, &ingredients);
            it.move_items(1, RESULT, CURSOR);
        })
        .await?;
    steve.order(|it| it.move_items(1, CURSOR, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:netherite_sword\",count:1,components:{\"minecraft:custom_name\":\"Sharp\"}")
        .await?;

    steve.move_stack(MATERIAL, own(2)).await?;
    live.has(&steve, 2, "id:\"minecraft:netherite_ingot\",count:2").await?;
    for (slot, place) in (3..).zip([TEMPLATE, INPUT, MATERIAL]) {
        steve.move_stack(own(slot), place).await?;
    }
    let trim = recipe(&steve, "a trim", |_, it| it.recipe_type == CraftingDataType::SmithingTrim)?;
    steve
        .order(|it| {
            it.craft(crafts(&trim, 1), result("minecraft:iron_chestplate", 1), 1, &ingredients);
            it.move_items(1, RESULT, own(21));
        })
        .await?;
    let trimmed = "id:\"minecraft:iron_chestplate\",components:{\"minecraft:trim\":\
        {material:\"minecraft:emerald\",pattern:\"minecraft:coast\"}}";
    live.has(&steve, 21, trimmed).await?;
    // What is left in the window comes back
    steve.close_container().await?;
    live.has_data("entity Steve Inventory[{id:\"minecraft:coast_armor_trim_smithing_template\",count:1}]").await?;
    live.has_data("entity Steve Inventory[{id:\"minecraft:emerald\",count:4}]").await?;
    // The template comes back into the hand. A click with something else than the proxy knows there is ignored.
    steve.until("they have the template again", |state| state.has(own(0)).1 > 0).await?;
    live.open_again_with_all_items(&steve, X, ContainerType::SmithingTable).await?;
    ensure!(
        steve.state().has(own(20)) == ("minecraft:netherite_sword", 1),
        "the client has {:?}",
        steve.state().has(own(20))
    );
    let chestplate = steve.state().item_in(own(21));
    let nbt = format!("{:?}", nbt_of(&chestplate));
    ensure!(nbt.contains("coast") && nbt.contains("emerald"), "the client does not see the trim: {nbt}");
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

pub async fn brewing(live: &Live) -> Result<()> {
    const X: i32 = 4300;
    const INGREDIENT: Slot = (Type::BrewingInput, 0);
    const FUEL: Slot = (Type::BrewingFuel, 4);
    let bottle = |slot| (Type::BrewingResult, slot);
    let steve = live.join_at("Steve", X, 0).await?;
    // A stand of an earlier run would keep its fuel and its items
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    steve
        .until("there is no brewing stand", |state| state.block(X, GROUND, 2).is_some_and(|it| it == "minecraft:air"))
        .await?;
    let water = "minecraft:potion[minecraft:potion_contents={potion:\"minecraft:water\"}]";
    for (slot, item) in
        (0..).zip([water, water, "minecraft:nether_wart 5", "minecraft:blaze_powder 2", "minecraft:breeze_rod"])
    {
        live.give(&steve, slot, item).await?;
    }
    // Whatever Java brews with, and nothing else
    for (item, brews) in [
        ("minecraft:nether_wart", true),
        ("minecraft:breeze_rod", true),
        ("minecraft:slime", true),
        ("minecraft:stone", true),
        ("minecraft:web", true),
        ("minecraft:stick", false),
        ("minecraft:bone", false),
    ] {
        let state = steve.state();
        let has =
            state.potion_mixes.iter().any(|it| state.item_names.get(&it.reagent_id).is_some_and(|name| name == item));
        ensure!(has == brews, "the client may {}brew with {item}", if has { "" } else { "not " });
    }
    live.open(&steve, X, "brewing_stand", ContainerType::BrewingStand).await?;

    // The rod fits, but does nothing with water
    steve.move_stack(own(4), INGREDIENT).await?;
    live.has_data(&format!("block {X} {GROUND} 2 Items[{{Slot:3b,id:\"minecraft:breeze_rod\"}}]")).await?;
    steve.move_stack(INGREDIENT, own(4)).await?;

    steve.move_stack(own(3), FUEL).await?;
    steve
        .until("there is fuel", |state| {
            state.window_data.get(&1) == Some(&20) && state.window_data.get(&2) == Some(&20) && state.has(FUEL).1 == 1
        })
        .await?;
    steve.move_stack(own(0), bottle(1)).await?;
    steve.move_stack(own(1), bottle(3)).await?;
    steve.move_stack(own(2), INGREDIENT).await?;
    steve.until("it brews", |state| state.window_data.get(&0).is_some_and(|left| (1..=400).contains(left))).await?;
    let left = steve.state().window_data[&0];
    steve.until("the bar moves", |state| state.window_data.get(&0).is_some_and(|now| *now > 0 && *now < left)).await?;
    ensure!(steve.state().window_data.get(&1) == Some(&19), "the fuel is at {:?}", steve.state().window_data.get(&1));
    // Nobody wants to wait for the rest
    live.command(&format!("data merge block {X} {GROUND} 2 {{BrewTime:10s}}")).await?;
    steve.until("it is done", |state| state.window_data.get(&0) == Some(&0) && state.has(INGREDIENT).1 == 4).await?;
    for slot in [0, 2] {
        let potion =
            "id:\"minecraft:potion\",components:{\"minecraft:potion_contents\":{potion:\"minecraft:awkward\"}}";
        live.has_data(&format!("block {X} {GROUND} 2 Items[{{Slot:{slot}b,{potion}}}]")).await?;
    }
    // Bedrock numbers the potions: 4 is awkward
    for slot in [1, 3] {
        steve.until("they see the potions", |state| state.item_in(bottle(slot)).damage == 4).await?;
    }
    steve.move_stack(bottle(1), own(30)).await?;
    live.has(&steve, 30, "id:\"minecraft:potion\"").await?;
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

pub async fn beacon(live: &Live) -> Result<()> {
    const PAYMENT: Slot = (Type::BeaconPayment, 27);
    // As Bedrock counts them
    const SPEED: i32 = 1;
    const STRENGTH: i32 = 5;
    const REGENERATION: i32 = 10;
    let (small, big) = (4400, 4450);
    let steve = live.join_at("Steve", small, 0).await?;
    live.give(&steve, 0, "minecraft:iron_ingot 3").await?;
    let build = |x: i32, levels: i32| {
        let base = |level: i32| {
            let y = GROUND - level;
            format!("fill {} {y} {} {} {y} {} minecraft:iron_block", x - level, 2 - level, x + level, 2 + level)
        };
        (1..=levels).map(base).chain([format!("setblock {x} {GROUND} 2 minecraft:beacon")]).collect::<Vec<_>>()
    };
    live.command(&format!("forceload add {} -8 {} 8", small - 8, big + 8)).await?;
    for command in build(small, 1).into_iter().chain(build(big, 4)) {
        live.command(&command).await?;
    }
    live.has_data(&format!("block {small} {GROUND} 2 {{Levels:1}}")).await?;
    live.has_data(&format!("block {big} {GROUND} 2 {{Levels:4}}")).await?;

    let pay = |primary_effect, secondary_effect| {
        move |it: &mut geyserite_test_harness::client::Order| {
            it.action(ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect });
            it.destroy(1, PAYMENT);
        }
    };
    live.open_again(&steve, small, ContainerType::Beacon).await?;
    steve.move_some(1, own(0), PAYMENT).await?;
    // A small one can not do that, and a server throws everybody out who asks for it
    steve.refused_order(pay(STRENGTH, 0)).await?;
    steve.until("they have the ingot back", |state| state.has(PAYMENT) == ("minecraft:iron_ingot", 1)).await?;
    steve.order(pay(SPEED, 0)).await?;
    live.has_data(&format!("block {small} {GROUND} 2 {{primary_effect:\"minecraft:speed\"}}")).await?;
    closes_by_itself(&steve).await?;

    live.teleport(&steve, big, GROUND, 0).await?;
    live.open_again(&steve, big, ContainerType::Beacon).await?;
    steve.move_some(1, own(0), PAYMENT).await?;
    steve.order(pay(STRENGTH, REGENERATION)).await?;
    let effects = "primary_effect:\"minecraft:strength\",secondary_effect:\"minecraft:regeneration\"";
    live.has_data(&format!("block {big} {GROUND} 2 {{{effects}}}")).await?;
    steve
        .until("they see the effects of the beacon", |state| {
            let beacon = state.block_entities.get(&(big, GROUND, 2));
            beacon.is_some_and(|it| {
                (it.get_int("primary"), it.get_int("secondary")) == (Some(STRENGTH), Some(REGENERATION))
            })
        })
        .await?;
    closes_by_itself(&steve).await?;
    live.has(&steve, 0, "id:\"minecraft:iron_ingot\",count:1").await?;
    live.command(&format!("forceload remove {} -8 {} 8", small - 8, big + 8)).await?;
    steve.leave().await;
    Ok(())
}

/// The client closes some windows after it has got what it wanted.
async fn closes_by_itself(client: &Client) -> Result<()> {
    if client.state().open_container.is_some() {
        client.close_container().await?;
    }
    Ok(())
}

pub async fn stonecutter(live: &Live) -> Result<()> {
    const X: i32 = 4500;
    const INPUT: Slot = (Type::StonecutterInput, 3);
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 0, "minecraft:stone 6").await?;
    live.give(&steve, 1, "minecraft:stone").await?;
    live.give(&steve, 2, "minecraft:stone").await?;
    live.open(&steve, X, "stonecutter", ContainerType::Stonecutter).await?;
    steve.move_stack(own(0), INPUT).await?;
    let slabs = cuts(&steve, "minecraft:normal_stone_slab")?;
    steve
        .order(|it| {
            it.craft(crafts(&slabs, 1), result("minecraft:normal_stone_slab", 2), 1, &[(INPUT, 1)]);
            it.move_items(2, RESULT, CURSOR);
        })
        .await?;
    steve.order(|it| it.move_items(2, CURSOR, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:stone_slab\",count:2").await?;
    // Another recipe with the rest, all at once
    let bricks = cuts(&steve, "minecraft:stone_bricks")?;
    steve
        .order(|it| {
            it.craft(crafts(&bricks, 5), result("minecraft:stone_bricks", 1), 5, &[(INPUT, 5)]);
            it.move_items(5, RESULT, own(0));
        })
        .await?;
    // Java moves them to the last slot of the hotbar, and tells the client where they are
    live.has_data("entity Steve Inventory[{id:\"minecraft:stone_bricks\",count:5}]").await?;
    steve
        .until("they have five bricks", |state| {
            let bricks = (0..36).filter(|slot| state.has(own(*slot)) == ("minecraft:stone_bricks", 5));
            bricks.count() == 1
        })
        .await?;
    steve.until("nothing is left to cut", |state| state.has(INPUT).1 == 0).await?;
    // Java forgets the recipe with every new stack, after one that was used up at once or bit by bit
    for (slot, crafted) in [(1, 1), (2, 2)] {
        steve.move_stack(own(slot), INPUT).await?;
        steve
            .order(|it| {
                it.craft(crafts(&bricks, 1), result("minecraft:stone_bricks", 1), 1, &[(INPUT, 1)]);
                it.move_items(1, RESULT, own(21));
            })
            .await?;
        live.has(&steve, 21, &format!("id:\"minecraft:stone_bricks\",count:{crafted}")).await?;
    }
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

fn cuts(client: &Client, item: &str) -> Result<RecipeData> {
    recipe(client, &format!("{item} from stone"), |state, it| {
        let is_stone = |descriptor: &ItemDescriptor| matches!(descriptor, ItemDescriptor::Default { identifier: Some(name), aux_value: 0, .. } if name == "minecraft:stone");
        it.tag == "stonecutter" && makes(state, it, item) && it.inputs.iter().any(|input| is_stone(&input.descriptor))
    })
}

pub async fn cartography(live: &Live) -> Result<()> {
    const X: i32 = 4600;
    const INPUT: Slot = (Type::CartographyInput, 12);
    const ADDITIONAL: Slot = (Type::CartographyAdditional, 13);
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 0, "minecraft:map").await?;
    live.give(&steve, 1, "minecraft:paper 4").await?;
    live.give(&steve, 2, "minecraft:map 3").await?;
    steve.hold(0).await?;
    steve.use_item().await?;
    live.has(&steve, 0, "id:\"minecraft:filled_map\"").await?;
    steve.until("they have a map", |state| state.has(own(0)).0 == "minecraft:filled_map").await?;
    let map = "entity Steve Inventory[{id:\"minecraft:filled_map\"}].components.\"minecraft:map_id\"";
    let first = live.command(&format!("data get {map}")).await?;

    live.open(&steve, X, "cartography_table", ContainerType::Cartography).await?;
    // Bedrock also takes paper as the first item, to rename it. Java has no place for it there.
    let wrong = steve.order(|it| it.move_items(1, own(1), INPUT)).await;
    ensure!(wrong.is_err(), "the paper may lie where the map belongs");
    steve.until("they have the paper back", |state| state.has(own(1)).1 == 4 && state.has(INPUT).1 == 0).await?;

    steve.move_stack(own(0), INPUT).await?;
    steve.move_some(1, own(1), ADDITIONAL).await?;
    combine(&steve, INPUT, ADDITIONAL, 1, own(0)).await?;
    live.has(&steve, 0, "id:\"minecraft:filled_map\",count:1").await?;
    live.has(&steve, 1, "id:\"minecraft:paper\",count:3").await?;
    let zoomed = live.command(&format!("data get {map}")).await?;
    ensure!(first != zoomed, "the map has not become bigger: {zoomed}");

    // An empty map makes a copy
    steve.move_stack(own(0), INPUT).await?;
    steve.move_some(1, own(2), ADDITIONAL).await?;
    combine(&steve, INPUT, ADDITIONAL, 2, own(20)).await?;
    live.has(&steve, 20, "id:\"minecraft:filled_map\",count:2").await?;
    live.has(&steve, 2, "id:\"minecraft:map\",count:2").await?;
    steve.close_container().await?;
    live.open_again_with_all_items(&steve, X, ContainerType::Cartography).await?;
    ensure!(
        steve.state().has(own(20)) == ("minecraft:filled_map", 2),
        "the client has {:?}",
        steve.state().has(own(20))
    );
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

async fn combine(steve: &Client, input: Slot, additional: Slot, count: u8, to: Slot) -> Result<()> {
    steve
        .order(|it| {
            it.text("");
            let recipe = ItemStackRequestAction::CraftRecipeOptional { recipe_network_id: 0, filtered_string_index: 0 };
            it.craft(recipe, result("minecraft:filled_map", count.into()), 1, &[(input, 1), (additional, 1)]);
            it.move_items(count, RESULT, to);
        })
        .await
}

pub async fn loom(live: &Live) -> Result<()> {
    const X: i32 = 4700;
    const BANNER: Slot = (Type::LoomInput, 9);
    const DYE: Slot = (Type::LoomDye, 10);
    const PATTERN: Slot = (Type::LoomMaterial, 11);
    const RED: i32 = 1;
    let steve = live.join_at("Steve", X, 0).await?;
    for (slot, item) in (0..).zip([
        "minecraft:white_banner 2",
        "minecraft:red_dye 3",
        "minecraft:creeper_banner_pattern",
        "minecraft:bone_meal",
    ]) {
        live.give(&steve, slot, item).await?;
    }
    live.open(&steve, X, "loom", ContainerType::Loom).await?;
    // It is a dye on Bedrock
    let wrong = steve.order(|it| it.move_items(1, own(3), DYE)).await;
    ensure!(wrong.is_err(), "bone meal is a dye");
    steve.until("they have the bone meal back", |state| state.has(own(3)).1 == 1 && state.has(DYE).1 == 0).await?;

    steve.move_stack(own(0), BANNER).await?;
    steve.move_stack(own(1), DYE).await?;
    weave(&steve, &[("bs", RED)], &[(BANNER, 1), (DYE, 1)], own(20)).await?;
    let stripe = "{color:\"red\",pattern:\"minecraft:stripe_bottom\"}";
    live.has(&steve, 20, &format!("count:1,components:{{\"minecraft:banner_patterns\":[{stripe}]}}")).await?;

    // With a pattern item, on top of the first one
    steve.move_stack(BANNER, own(0)).await?;
    steve.move_stack(own(20), BANNER).await?;
    steve.move_stack(own(2), PATTERN).await?;
    weave(&steve, &[("bs", RED), ("cre", RED)], &[(BANNER, 1), (DYE, 1)], own(21)).await?;
    let both = format!("[{stripe},{{color:\"red\",pattern:\"minecraft:creeper\"}}]");
    live.has(&steve, 21, &format!("count:1,components:{{\"minecraft:banner_patterns\":{both}}}")).await?;
    steve.move_stack(PATTERN, own(2)).await?;
    live.has(&steve, 2, "id:\"minecraft:creeper_banner_pattern\"").await?;
    steve.close_container().await?;
    live.open_again_with_all_items(&steve, X, ContainerType::Loom).await?;
    let nbt = format!("{:?}", nbt_of(&steve.state().item_in(own(21))));
    ensure!(nbt.contains("\"bs\"") && nbt.contains("\"cre\""), "the client does not see both patterns: {nbt}");
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

/// Adds the last of the patterns to a banner.
async fn weave(steve: &Client, patterns: &[(&str, i32)], ingredients: &[(Slot, u8)], to: Slot) -> Result<()> {
    let layer = |(pattern, color): &(&str, i32)| {
        nbtx::Value::Compound(
            [
                ("Pattern".to_owned(), nbtx::Value::String((*pattern).to_owned())),
                ("Color".to_owned(), nbtx::Value::Int(*color)),
            ]
            .into(),
        )
    };
    let tag = nbtx::Value::Compound(
        [("Patterns".to_owned(), nbtx::Value::List(patterns.iter().map(layer).collect()))].into(),
    );
    let mut banner = result("minecraft:banner", 1);
    banner.item.damage = 15;
    banner.item.nbt_data = nbtx::to_le_bytes(&tag)?;
    let pattern_id = patterns.last().context("no pattern")?.0.to_owned();
    steve
        .order(|it| {
            it.craft(ItemStackRequestAction::CraftLoom { pattern_id, times_crafted: 1 }, banner, 1, ingredients);
            it.move_items(1, RESULT, to);
        })
        .await
}

pub async fn enchanting(live: &Live) -> Result<()> {
    const X: i32 = 4800;
    const ITEM: Slot = (Type::EnchantingInput, 14);
    const LAPIS: Slot = (Type::EnchantingMaterial, 15);
    const BEDROCK_ENCHANTMENTS: u32 = 42;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("experience set Steve 30 levels").await?;
    live.give(&steve, 0, "minecraft:diamond_sword").await?;
    live.give(&steve, 1, "minecraft:lapis_lazuli 5").await?;
    live.open(&steve, X, "enchanting_table", ContainerType::Enchantment).await?;
    let since = steve.now();
    steve.move_stack(own(0), ITEM).await?;
    steve.move_stack(own(1), LAPIS).await?;
    // Without bookshelves the others are missing at times, but never the first one
    let offered = steve
        .packet::<PlayerEnchantOptionsPacket>(since, "there is an option", |it| {
            it.options.first().is_some_and(|option| option.cost > 0 && option.enchant_net_id != 0)
        })
        .await?;
    let option = offered.options.first().context("no option")?;
    ensure!(!option.enchants1.is_empty() && !option.enchant_name.is_empty(), "the option says nothing: {option:?}");
    let enchant =
        ItemStackRequestAction::CraftRecipe { recipe_network_id: option.enchant_net_id, number_of_requested_crafts: 1 };
    steve.order(|it| it.action(enchant)).await?;
    steve
        .until("the sword is enchanted", |state| format!("{:?}", nbt_of(&state.item_in(ITEM))).contains("ench"))
        .await?;
    steve.until("they paid with lapis", |state| state.has(LAPIS).1 == 4).await?;
    steve.until("they paid a level", |state| levels(state) == 29.0).await?;
    steve.move_stack(ITEM, own(0)).await?;
    let offered = &option.enchants1[0];
    let nbt = format!("{:?}", nbt_of(&steve.state().item_in(own(0))));
    // Sweeping Edge only exists on Java, so the client is offered an enchantment that it does not know
    let shown = if offered.enchant_type < BEDROCK_ENCHANTMENTS {
        format!("Short({})", offered.enchant_type)
    } else {
        "Lore".to_owned()
    };
    ensure!(nbt.contains(&shown), "the client was offered {offered:?} and got {nbt}");
    live.has_data("entity Steve Inventory[{Slot:0b}].components.\"minecraft:enchantments\"").await?;
    steve.close_container().await?;
    live.has_data("entity Steve Inventory[{id:\"minecraft:lapis_lazuli\",count:4}]").await?;
    steve.leave().await;
    Ok(())
}

pub async fn grindstone(live: &Live) -> Result<()> {
    const X: i32 = 4900;
    const INPUT: Slot = (Type::GrindstoneInput, 16);
    const ADDITIONAL: Slot = (Type::GrindstoneAdditional, 17);
    let steve = live.join_at("Steve", X, 0).await?;
    let sword = "minecraft:iron_sword[minecraft:damage=200]";
    live.give(&steve, 0, sword).await?;
    live.give(&steve, 1, sword).await?;
    live.give(&steve, 2, "minecraft:bow[minecraft:enchantments={\"minecraft:power\":3}]").await?;
    live.open(&steve, X, "grindstone", ContainerType::Grindstone).await?;
    let repair = || ItemStackRequestAction::CraftRepairAndDisenchant {
        recipe_network_id: 0,
        number_of_requested_crafts: 1,
        repair_cost: 0,
    };

    steve.move_stack(own(0), INPUT).await?;
    steve.move_stack(own(1), ADDITIONAL).await?;
    steve
        .order(|it| {
            it.craft(repair(), result("minecraft:iron_sword", 1), 1, &[(INPUT, 1), (ADDITIONAL, 1)]);
            it.move_items(1, RESULT, own(0));
        })
        .await?;
    // 50 and 50 uses are left, and 5 % of 250 on top
    live.has(&steve, 0, "id:\"minecraft:iron_sword\",components:{\"minecraft:damage\":138}").await?;
    live.has_nothing(&steve, 1).await?;

    steve.move_stack(own(2), ADDITIONAL).await?;
    steve
        .order(|it| {
            it.craft(repair(), result("minecraft:bow", 1), 1, &[(ADDITIONAL, 1)]);
            it.move_items(1, RESULT, CURSOR);
        })
        .await?;
    steve.order(|it| it.move_items(1, CURSOR, own(1))).await?;
    live.has(&steve, 1, "id:\"minecraft:bow\"").await?;
    live.has_no_data("entity Steve Inventory[{Slot:1b}].components.\"minecraft:enchantments\"").await?;
    steve.close_container().await?;
    live.open_again_with_all_items(&steve, X, ContainerType::Grindstone).await?;
    let nbt = format!("{:?}", nbt_of(&steve.state().item_in(own(1))));
    ensure!(!nbt.contains("ench"), "the client still sees an enchantment: {nbt}");
    let sword = steve.state().item_in(own(0));
    ensure!(format!("{:?}", nbt_of(&sword)).contains("Int(138)"), "the client sees another damage: {sword:?}");
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

pub async fn trade(live: &Live) -> Result<()> {
    const X: i32 = 5000;
    const FIRST: Slot = (Type::Trade2Ingredient1, 4);
    let villager = "minecraft:villager_v2";
    let steve = live.join_at("Steve", X, 0).await?;
    live.kill_leftovers().await?;
    live.give(&steve, 0, "minecraft:wheat 64").await?;
    live.command(&format!(
        "summon minecraft:villager {X}.5 {GROUND} 2.5 {{Tags:[\"live\"],NoAI:1b,\
            VillagerData:{{profession:\"minecraft:farmer\",level:2,type:\"minecraft:plains\"}},Offers:{{Recipes:[\
            {{buy:{{id:\"minecraft:bone\",count:1}},sell:{{id:\"minecraft:apple\",count:1}},maxUses:16}},\
            {{buy:{{id:\"minecraft:wheat\",count:10}},sell:{{id:\"minecraft:emerald\",count:2}},maxUses:16,xp:1}}]}}}}"
    ))
    .await?;
    steve.until("they see the villager", |state| state.entities_of(villager).next().is_some()).await?;
    let id = steve.state().entities.iter().find(|(_, it)| it.identifier == villager).map(|(id, _)| *id);
    let since = steve.now();
    steve.hold(8).await?;
    steve.click_entity(id.context("no villager")?, EntityClick::Interact).await?;
    steve.packet::<UpdateTradePacket>(since, "the villager trades with them", |_| true).await?;

    // The second trade has the net id 2. Its price comes out of the inventory, as the client does it
    // before it takes the result.
    let trade =
        |crafts| ItemStackRequestAction::CraftRecipe { recipe_network_id: 2, number_of_requested_crafts: crafts };
    steve.move_some(10, own(0), FIRST).await?;
    steve
        .order(|it| {
            it.craft(trade(1), result("minecraft:emerald", 2), 1, &[(FIRST, 10)]);
            it.move_items(2, RESULT, CURSOR);
        })
        .await?;
    steve.order(|it| it.move_items(2, CURSOR, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:emerald\",count:2").await?;
    live.has_data("entity @e[type=villager,tag=live,limit=1] Offers.Recipes[{uses:1}]").await?;
    // The server puts all the wheat they have into the slot, when they choose the trade
    let rest = |state: &ClientState| state.has(FIRST) == ("minecraft:wheat", 54) && state.has(own(0)).1 == 0;
    steve.until("the rest of the wheat is with the villager", rest).await?;

    // Into the inventory at once
    steve
        .order(|it| {
            it.craft(trade(1), result("minecraft:emerald", 2), 1, &[(FIRST, 10)]);
            it.move_items(2, RESULT, own(20));
        })
        .await?;
    live.has(&steve, 20, "id:\"minecraft:emerald\",count:4").await?;
    live.has_data("entity @e[type=villager,tag=live,limit=1] Offers.Recipes[{uses:2}]").await?;
    steve.close_container().await?;
    live.has_data("entity Steve Inventory[{id:\"minecraft:wheat\",count:44}]").await?;
    steve.until("they have the rest of the wheat", |state| state.has(own(0)) == ("minecraft:wheat", 44)).await?;
    live.command("kill @e[type=villager,tag=live]").await?;
    steve.leave().await;
    Ok(())
}

impl Live {
    /// Every window that opens shows all items of the player, as the server has them.
    async fn open_again_with_all_items(&self, client: &Client, x: i32, window: ContainerType) -> Result<()> {
        if client.state().open_container.is_some() {
            client.close_container().await?;
        }
        let since = client.now();
        self.open_again(client, x, window).await?;
        client
            .packet::<bedrock_protocol_rs::packet::InventoryContentPacket>(since, "they see their items", |it| {
                it.container_id == geyserite_test_harness::client::INVENTORY
            })
            .await?;
        Ok(())
    }
}

fn recipe(client: &Client, what: &str, check: impl Fn(&ClientState, &RecipeData) -> bool) -> Result<RecipeData> {
    let state = client.state();
    state
        .recipes
        .iter()
        .find(|it| check(&state, it))
        .cloned()
        .with_context(|| format!("the client does not know {what}"))
}

fn makes(state: &ClientState, recipe: &RecipeData, item: &str) -> bool {
    recipe.outputs.first().is_some_and(|output| state.item_name(output) == item)
}

fn crafts(recipe: &RecipeData, times: u8) -> ItemStackRequestAction {
    ItemStackRequestAction::CraftRecipe { recipe_network_id: recipe.net_id, number_of_requested_crafts: times }
}

fn levels(state: &ClientState) -> f32 {
    state.attributes.get("minecraft:player.level").copied().unwrap_or_default()
}

fn nbt_of(item: &ItemData) -> Option<nbtx::Value> {
    nbtx::from_le_bytes(&mut item.nbt_data.as_slice()).ok()
}

/// The name of an item if the server gave it one
fn shown_name(client: &Client, slot: Slot) -> String {
    let item = client.state().item_in(slot);
    let Some(nbtx::Value::Compound(tag)) = nbt_of(&item) else { return String::new() };
    let Some(nbtx::Value::Compound(display)) = tag.get("display") else { return String::new() };
    match display.get("Name") {
        Some(nbtx::Value::String(name)) => name.clone(),
        _ => String::new(),
    }
}
