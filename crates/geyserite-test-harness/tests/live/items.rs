//! Items that players move around and use

use std::collections::HashMap;
use std::io::Cursor;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    BroadcastAction, ContainerOpenPacket, ContainerType, CraftingDataPacket, EntityEventPacket, EntityEventType,
    ItemStackRequestAction, PositionTrackingDBClientRequestPacket, PositionTrackingDBServerBroadcastPacket,
};
use bedrock_protocol_rs::types::{ContainerSlotType as Type, EntityFlag};
use geyserite_test_harness::client::{
    chest, own, result, ClientState, EntityClick, Slot, ARMOR, CURSOR, INVENTORY, RESULT,
};
use nbtx::Value;
use tokio::time::sleep;

use crate::live::{Live, GROUND};
use crate::nbt::describe;

pub async fn move_and_split(live: &Live) -> Result<()> {
    const X: i32 = 6000;
    let stone = "minecraft:cobblestone";
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 0, "minecraft:cobblestone 60").await?;
    live.give(&steve, 9, "minecraft:bread 3").await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    live.open(&steve, X, "chest", ContainerType::Container).await?;
    let in_chest =
        |slot: u8, count: u8| format!("block {X} {GROUND} 2 Items[{{Slot:{slot}b,id:\"{stone}\",count:{count}}}]");

    // A right click takes half, and one more puts down a single one
    steve.order(|it| it.move_items(30, own(0), CURSOR)).await?;
    steve.order(|it| it.move_items(1, CURSOR, chest(0))).await?;
    steve.order(|it| it.move_items(1, CURSOR, chest(1))).await?;
    steve.order(|it| it.move_items(28, CURSOR, chest(2))).await?;
    for (slot, count) in [(0, 1), (1, 1), (2, 28)] {
        live.has_data(&in_chest(slot, count)).await?;
    }
    live.has(&steve, 0, &format!("id:\"{stone}\",count:30")).await?;
    // An uneven part of a stack, and the items spread over some slots
    steve.order(|it| it.move_items(7, own(0), CURSOR)).await?;
    steve
        .order(|it| {
            for slot in 3..6 {
                it.move_items(2, CURSOR, chest(slot));
            }
        })
        .await?;
    steve.order(|it| it.move_items(1, CURSOR, chest(0))).await?;
    for (slot, count) in [(0, 2), (3, 2), (4, 2), (5, 2)] {
        live.has_data(&in_chest(slot, count)).await?;
    }
    // A shift click fills up what is there first
    steve
        .order(|it| {
            it.move_items(4, chest(2), own(35));
        })
        .await?;
    steve
        .order(|it| {
            it.move_items(20, chest(2), own(35));
            it.move_items(4, chest(2), own(34));
        })
        .await?;
    live.has(&steve, 35, &format!("id:\"{stone}\",count:24")).await?;
    live.has(&steve, 34, &format!("id:\"{stone}\",count:4")).await?;
    live.has_no_data(&format!("block {X} {GROUND} 2 Items[{{Slot:2b}}]")).await?;
    // All of it to the other side
    steve.order(|it| it.move_items(23, own(0), chest(26))).await?;
    live.has_nothing(&steve, 0).await?;
    live.has_data(&in_chest(26, 23)).await?;

    // Two slots change places, over the cursor and with a key of the hotbar
    steve.order(|it| it.move_items(3, own(9), CURSOR)).await?;
    steve.order(|it| it.swap(CURSOR, chest(26))).await?;
    steve.order(|it| it.move_items(23, CURSOR, own(9))).await?;
    live.has(&steve, 9, &format!("id:\"{stone}\",count:23")).await?;
    live.has_data(&format!("block {X} {GROUND} 2 Items[{{Slot:26b,id:\"minecraft:bread\",count:3}}]")).await?;
    steve.order(|it| it.swap(chest(26), own(4))).await?;
    live.has(&steve, 4, "id:\"minecraft:bread\",count:3").await?;

    steve.order(|it| it.drop_items(1, own(4))).await?;
    live.has(&steve, 4, "id:\"minecraft:bread\",count:2").await?;
    steve.order(|it| it.drop_items(2, own(4))).await?;
    live.has_nothing(&steve, 4).await?;
    let near = format!("positioned {X} {GROUND} 0 if entity");
    live.server_says(&format!("execute {near} @e[type=item,distance=..8,nbt={{Item:{{count:2}}}}]"), "Test passed")
        .await?;

    // The client and the server have the same in every slot
    let known = |state: &ClientState| -> Vec<(String, u16)> {
        let slots = (0..36).map(own).chain((0..27).map(chest));
        slots.map(|slot| state.has(slot)).map(|(name, count)| (name.to_owned(), count)).collect()
    };
    let before = known(&steve.state());
    steve.close_container().await?;
    live.open_again(&steve, X, ContainerType::Container).await?;
    steve.until("they see the same as before", |state| known(state) == before).await?;
    steve.close_container().await?;
    live.command(&format!("execute positioned {X} {GROUND} 0 run kill @e[type=item,distance=..8]")).await?;
    steve.leave().await;
    Ok(())
}

pub async fn equipment(live: &Live) -> Result<()> {
    const X: i32 = 6100;
    const HEAD: Slot = (Type::Armor, 0);
    const CHEST: Slot = (Type::Armor, 1);
    const HAND: Slot = (Type::Offhand, 1);
    let steve = live.join_at("Steve", X, 0).await?;
    for (slot, item) in (0..).zip([
        "minecraft:iron_helmet",
        "minecraft:golden_helmet",
        "minecraft:torch 5",
        "minecraft:diamond_boots",
        "minecraft:feather[minecraft:glider={},minecraft:equippable={slot:\"chest\"}]",
    ]) {
        live.give(&steve, slot, item).await?;
    }
    steve.open_inventory().await?;
    let wears = |slot: &str, item: &str| format!("entity Steve equipment.{slot}{{id:\"minecraft:{item}\"}}");

    steve.order(|it| it.move_items(1, own(0), HEAD)).await?;
    live.has_data(&wears("head", "iron_helmet")).await?;
    live.has_nothing(&steve, 0).await?;
    steve.order(|it| it.swap(own(1), HEAD)).await?;
    live.has_data(&wears("head", "golden_helmet")).await?;
    live.has(&steve, 1, "id:\"minecraft:iron_helmet\"").await?;
    // A torch is no helmet
    let wrong = steve.order(|it| it.move_items(1, own(2), (Type::Armor, 2))).await;
    live.has_no_data("entity Steve equipment.legs").await?;
    live.has(&steve, 2, "count:5").await?;
    steve
        .until("they have all torches", |state| state.has(own(2)).1 == 5 && state.slot(ARMOR, 2).1 == 0)
        .await
        .with_context(|| format!("wearing a torch: {wrong:?}"))?;

    steve.order(|it| it.move_items(3, own(2), HAND)).await?;
    live.has_data(&wears("offhand", "torch")).await?;
    live.has_data("entity Steve equipment.offhand{count:3}").await?;
    live.has(&steve, 2, "count:2").await?;
    steve.order(|it| it.move_items(1, HAND, own(2))).await?;
    live.has(&steve, 2, "count:3").await?;

    // Whatever glides is an elytra on Bedrock
    // Who puts it on in the window sees that when the server sends the slot, as in Java
    live.command("item replace entity Steve armor.chest from entity Steve hotbar.4").await?;
    live.has_data(&wears("chest", "feather")).await?;
    steve.until("they wear an elytra", |state| state.has(CHEST) == ("minecraft:elytra", 1)).await?;
    ensure!(steve.state().has(own(4)) == ("minecraft:feather", 1), "it is no feather in the hotbar");
    live.command("item replace entity Steve armor.chest with minecraft:air").await?;
    steve.until("they wear nothing", |state| state.has(CHEST).1 == 0).await?;
    steve.close_container().await?;

    // Using armor puts it on
    steve.hold(3).await?;
    steve.use_item().await?;
    live.has_data(&wears("feet", "diamond_boots")).await?;
    steve.until("they wear the boots", |state| state.slot(ARMOR, 3) == ("minecraft:diamond_boots", 1)).await?;
    steve.until("the hand is empty", |state| state.has(own(3)).1 == 0).await?;
    // The server takes everything off
    live.command("item replace entity Steve armor.head with minecraft:air").await?;
    steve.until("the helmet is gone", |state| state.has(HEAD).1 == 0).await?;
    steve.leave().await;
    Ok(())
}

/// All recipes get new ids while items lie in the grid.
pub async fn reload_recipes(live: &Live) -> Result<()> {
    const X: i32 = 6200;
    let grid = |slot: u8| (Type::CraftingInput, 32 + slot);
    let steve = live.join_at("Steve", X, 0).await?;
    let _ = live.command("recipe give Steve minecraft:stick").await;
    live.give(&steve, 0, "minecraft:oak_planks 6").await?;
    live.open(&steve, X, "crafting_table", ContainerType::Workbench).await?;
    steve.move_some(2, own(0), grid(0)).await?;
    steve.move_some(2, own(0), grid(3)).await?;

    let since = steve.now();
    live.command("minecraft:reload").await?;
    steve.packet::<CraftingDataPacket>(since, "the recipes are new", |it| it.clean_recipes).await?;
    let sticks = |state: &ClientState| {
        let makes = |output| state.item_name(output) == "minecraft:stick";
        let found = state.recipes.iter().find(|it| it.tag == "crafting_table" && it.outputs.first().is_some_and(makes));
        found.map(|it| it.net_id)
    };
    steve
        .until("the planks are in the grid again and the sticks have a recipe", |state| {
            sticks(state).is_some() && state.has(grid(0)).1 == 2 && state.has(grid(3)).1 == 2
        })
        .await?;
    let recipe_network_id = sticks(&steve.state()).context("no recipe")?;
    let craft = || ItemStackRequestAction::CraftRecipe { recipe_network_id, number_of_requested_crafts: 1 };
    steve
        .order(|it| {
            it.craft(craft(), result("minecraft:stick", 4), 1, &[(grid(0), 1), (grid(3), 1)]);
            it.move_items(4, RESULT, CURSOR);
        })
        .await?;
    steve
        .order(|it| {
            it.craft(craft(), result("minecraft:stick", 4), 1, &[(grid(0), 1), (grid(3), 1)]);
            it.move_items(4, RESULT, own(20));
        })
        .await?;
    steve.order(|it| it.move_items(4, CURSOR, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:stick\",count:8").await?;
    steve.close_container().await?;
    live.has(&steve, 0, "id:\"minecraft:oak_planks\",count:2").await?;
    steve.leave().await;
    Ok(())
}

pub async fn crossbow(live: &Live) -> Result<()> {
    const X: i32 = 6300;
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 0, "minecraft:crossbow").await?;
    live.give(&steve, 1, "minecraft:arrow 3").await?;
    steve.hold(0).await?;
    let is_loaded = |state: &ClientState| {
        let crossbow = state.item_in(own(0));
        let nbt = nbtx::from_le_bytes::<Value, _>(&mut crossbow.nbt_data.as_slice());
        nbt.is_ok_and(|nbt| format!("{nbt:?}").contains("chargedItem"))
    };
    for left in [2, 1] {
        steve.use_item().await?;
        let loaded = "components:{\"minecraft:charged_projectiles\":[{id:\"minecraft:arrow\"}]}";
        live.has(&steve, 0, loaded).await?;
        steve.until("the crossbow is loaded", is_loaded).await?;
        live.has(&steve, 1, &format!("id:\"minecraft:arrow\",count:{left}")).await?;
        steve.until("they have fewer arrows", |state| state.has(own(1)).1 == left).await?;
        let near = format!("execute positioned {X} {GROUND} 0 if entity @e[type=arrow,distance=..120]");
        live.server_says(&near, "Test failed").await?;
        steve.use_item().await?;
        live.server_says(&near, "Test passed").await?;
        steve.until("the crossbow is empty", |state| !is_loaded(state)).await?;
        live.has_no_data("entity Steve Inventory[{Slot:0b}].components.\"minecraft:charged_projectiles\"[0]").await?;
        live.command("kill @e[type=arrow]").await?;
    }
    steve.leave().await;
    Ok(())
}

/// Java looks for the block in front of the player itself. The client looks straight ahead all the
/// time, so these only work if the server is told where the click was.
pub async fn aim(live: &Live) -> Result<()> {
    const X: i32 = 6400;
    const UP: i32 = 1;
    const NORTH: i32 = 2;
    let steve = live.join_at("Steve", X, 0).await?;
    steve
        .until("they see everything around them", |state| {
            [(X - 4, -4), (X - 4, 4), (X + 4, -4), (X + 4, 4)]
                .iter()
                .all(|(x, z)| state.block(*x, GROUND, *z).is_some())
        })
        .await?;
    live.command(&format!("fill {} {GROUND} -4 {} {} 4 minecraft:air", X - 4, X + 4, GROUND + 3)).await?;
    // Of an earlier run, if there is one
    live.paper.run(&format!("kill @e[type=oak_boat,x={X},y={GROUND},z=0,distance=..10]")).await?;
    live.command(&format!("setblock {X} {} 3 minecraft:stone", GROUND + 1)).await?;
    live.give(&steve, 0, "minecraft:water_bucket").await?;
    live.give(&steve, 1, "minecraft:oak_boat").await?;
    let water = |x: i32, y: i32, z: i32| format!("execute if block {x} {y} {z} minecraft:water[level=0]");
    let has_water = |x: i32, y: i32, z: i32| {
        move |state: &ClientState| matches!(state.block(x, y, z), Some("minecraft:water" | "minecraft:flowing_water"))
    };

    // Behind the player, near the edge of the block
    steve.hold(0).await?;
    steve.click_block_at((X + 2, GROUND - 1, -2), UP, (0.95, 1.0, 0.05)).await?;
    live.server_says(&water(X + 2, GROUND, -2), "Test passed").await?;
    live.has(&steve, 0, "id:\"minecraft:bucket\"").await?;
    steve.until("the bucket is empty", |state| state.has(own(0)) == ("minecraft:bucket", 1)).await?;
    steve.until("they see the water", has_water(X + 2, GROUND, -2)).await?;
    // The client clicks on the water itself to take it
    steve.click_block_at((X + 2, GROUND, -2), UP, (0.3, 0.8, 0.7)).await?;
    live.server_says(&water(X + 2, GROUND, -2), "Test failed").await?;
    live.has(&steve, 0, "id:\"minecraft:water_bucket\"").await?;
    steve.until("the bucket is full", |state| state.has(own(0)) == ("minecraft:water_bucket", 1)).await?;
    // The side of a block above the ground
    steve.click_block_at((X, GROUND + 1, 3), NORTH, (0.1, 0.9, 0.0)).await?;
    live.server_says(&water(X, GROUND + 1, 2), "Test passed").await?;
    live.command(&format!("fill {} {GROUND} -4 {} {} 4 minecraft:air", X - 4, X + 4, GROUND + 3)).await?;
    steve.until("the water is gone", |state| state.block(X, GROUND + 1, 2) == Some("minecraft:air")).await?;

    steve.hold(1).await?;
    steve.click_block_at((X - 3, GROUND - 1, 1), UP, (0.25, 1.0, 0.75)).await?;
    let boat = format!("execute if entity @e[type=oak_boat,x={}.25,y={GROUND},z=1.75,distance=..0.2]", X - 3);
    live.server_says(&boat, "Test passed").await?;
    live.has_nothing(&steve, 1).await?;
    steve.until("they see the boat", |state| state.entities_of("minecraft:boat").next().is_some()).await?;
    steve.until("the hand is empty", |state| state.has(own(1)).1 == 0).await?;
    ensure!(steve.state().has(own(0)).1 == 1, "the bucket is gone");
    live.command("kill @e[type=oak_boat]").await?;
    steve.leave().await;
    Ok(())
}

/// The client asks where a compass points to.
pub async fn lodestone_compass(live: &Live) -> Result<()> {
    const X: i32 = 4440;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command(&format!("setblock {X} {GROUND} 3 minecraft:lodestone")).await?;
    steve.until("the lodestone is there", |state| state.block(X, GROUND, 3) == Some("minecraft:lodestone")).await?;
    live.give(&steve, 0, "minecraft:compass").await?;
    steve.hold(0).await?;
    steve.click_block(X, GROUND, 3).await?;
    live.has(
        &steve,
        0,
        &format!("components:{{\"minecraft:lodestone_tracker\":{{target:{{pos:[I;{X},{GROUND},3]}}}}}}"),
    )
    .await?;
    let handle_in = |state: &ClientState, slot: usize| {
        let item = state.item(INVENTORY, slot).filter(|it| state.item_name(it) == "minecraft:lodestone_compass")?;
        let tag: HashMap<String, Value> = nbtx::from_le_bytes(&mut Cursor::new(&item.nbt_data)).ok()?;
        match tag.get("trackingHandle") {
            Some(Value::Int(handle)) => Some(*handle),
            _ => None,
        }
    };
    let handle = |slot: usize| handle_in(&steve.state(), slot);
    steve
        .until("they have the lodestone compass", |state| state.slot(INVENTORY, 0).0 == "minecraft:lodestone_compass")
        .await?;
    let answer = async |handle: i32| -> Result<PositionTrackingDBServerBroadcastPacket> {
        let since = steve.now();
        steve.send(&PositionTrackingDBClientRequestPacket::new(handle)).await?;
        steve
            .packet(since, "they hear about the lodestone", |it: &PositionTrackingDBServerBroadcastPacket| {
                it.tracking_id == handle
            })
            .await
    };
    let position = async |handle: i32| -> Result<String> {
        let answer = answer(handle).await?;
        ensure!(answer.action == BroadcastAction::Update, "the lodestone {handle} is {:?}", answer.action);
        let tag: HashMap<String, Value> = nbtx::from_net_bytes(&mut Cursor::new(&answer.tag))?;
        Ok(describe(&tag))
    };
    let first = handle(0).context("the compass has no number")?;
    for _ in 0..2 {
        let seen = position(first).await?;
        let wanted = format!("{{dim:0,id:\"0x{first:08X}\",pos:[{X},{GROUND},3],status:0b,version:1b}}");
        ensure!(seen == wanted, "the lodestone is at {seen} instead of {wanted}");
    }
    // Another one, in another dimension
    let nether =
        "minecraft:compass[lodestone_tracker={target:{pos:[I;1,2,3],dimension:\"minecraft:the_nether\"},tracked:0b}]";
    live.give(&steve, 1, nether).await?;
    let second = handle(1).context("the second compass has no number")?;
    ensure!(second != first, "both compasses have the number {first}");
    let seen = position(second).await?;
    ensure!(seen.starts_with("{dim:1,") && seen.contains("pos:[1,2,3]"), "the lodestone in the Nether is at {seen}");

    // Without its lodestone, a compass does not know where to point
    live.command(&format!("setblock {X} {GROUND} 3 minecraft:air")).await?;
    steve.until("the compass lost its lodestone", |state| handle_in(state, 0) == Some(0)).await?;
    let lost = answer(0).await?;
    ensure!(lost.action == BroadcastAction::NotFound, "a lodestone that is gone is {:?}", lost.action);
    steve.leave().await;
    Ok(())
}

/// A cart with a chest has no block that the client could open, so it gets one near the player. The
/// Nether of Bedrock ends at 128, where they stand.
pub async fn chest_above_the_nether(live: &Live) -> Result<()> {
    const X: i32 = 6500;
    const Y: i32 = 128;
    let cart = "minecraft:chest_minecart";
    let run = "execute in minecraft:the_nether run";
    let steve = live.join_at("Steve", X, 0).await?;
    live.command(&format!("{run} forceload add {X} 0")).await?;
    live.server_says(&format!("execute in minecraft:the_nether if loaded {X} {Y} 0"), "Test passed").await?;
    live.command(&format!("{run} fill {} {Y} 0 {} {} 3 minecraft:air", X - 1, X + 1, Y + 3)).await?;
    live.command(&format!("{run} tp Steve {X}.5 {Y} 0.5")).await?;
    steve
        .until("they are on the roof of the Nether", |state| {
            state.dimension == 1 && !state.changes_dimension && (state.feet().y - Y as f32).abs() < 0.1
        })
        .await?;
    live.command(&format!(
        "{run} summon minecraft:chest_minecart {X}.5 {Y} 2.5 \
            {{Tags:[\"live\"],Items:[{{Slot:4b,id:\"minecraft:apple\",count:3}}]}}"
    ))
    .await?;
    steve.until("they see the cart", |state| state.entities_of(cart).next().is_some()).await?;
    let id = steve.state().entities.iter().find(|(_, it)| it.identifier == cart).map(|(id, _)| *id);
    let since = steve.now();
    steve.click_entity(id.context("no cart")?, EntityClick::Interact).await?;
    steve
        .packet::<ContainerOpenPacket>(since, "the chest is in the world of the client", |it| {
            it.container_type == ContainerType::Container && it.block_position_y == Y - 2
        })
        .await?;
    steve.until("they see what is in it", |state| state.has(chest(4)) == ("minecraft:apple", 3)).await?;
    steve.move_stack(chest(4), own(3)).await?;
    live.has(&steve, 3, "id:\"minecraft:apple\",count:3").await?;
    steve.close_container().await?;

    live.command(&format!("{run} kill @e[type=chest_minecart,tag=live]")).await?;
    live.command(&format!("{run} forceload remove {X} 0")).await?;
    steve.leave().await;
    Ok(())
}

pub async fn eat_and_drink(live: &Live) -> Result<()> {
    const X: i32 = 6600;
    let steve = live.join_at("Steve", X, 0).await?;
    let hunger = |state: &ClientState| state.attributes.get("minecraft:player.hunger").copied().unwrap_or_default();
    live.command("effect give Steve minecraft:hunger 30 255").await?;
    steve.until("they are hungry", |state| hunger(state) <= 8.0).await?;
    live.command("effect clear Steve").await?;
    live.give(&steve, 0, "minecraft:bread 3").await?;
    steve.hold(0).await?;
    let id = steve.state().runtime_id;
    let is_eating = |state: &ClientState| state.metadata.has_flag(EntityFlag::UsingItem);

    // Twice, as the client can't eat again if it does not know that it is done
    for left in [2, 1] {
        let before = hunger(&steve.state());
        let since = steve.now();
        steve.use_item().await?;
        steve.until("they eat", is_eating).await?;
        live.has(&steve, 0, &format!("id:\"minecraft:bread\",count:{left}")).await?;
        steve
            .packet::<EntityEventPacket>(since, "they are done with eating", |it| {
                it.runtime_entity_id == id && it.event_type == EntityEventType::UseItem
            })
            .await?;
        steve
            .until("there is less bread and less hunger", |state| {
                state.has(own(0)).1 == left && !is_eating(state) && hunger(state) == before + 5.0
            })
            .await?;
    }
    // Letting go too early
    let before = hunger(&steve.state());
    steve.use_item().await?;
    steve.until("they eat", is_eating).await?;
    sleep(Duration::from_millis(500)).await;
    steve.release_item().await?;
    steve.until("they stop", |state| !is_eating(state)).await?;
    sleep(Duration::from_millis(1500)).await;
    live.has(&steve, 0, "id:\"minecraft:bread\",count:1").await?;
    let left = {
        let state = steve.state();
        (state.has(own(0)).1, hunger(&state))
    };
    ensure!(left == (1, before), "they ate all the same: {left:?}");

    live.command("effect give Steve minecraft:glowing 60").await?;
    for (slot, item, full, empty) in [
        // Nobody eats it who is not hungry, which they are not after the honey
        (3, "minecraft:rabbit_stew", "minecraft:rabbit_stew", "minecraft:bowl"),
        (1, "minecraft:honey_bottle", "minecraft:honey_bottle", "minecraft:glass_bottle"),
        (
            2,
            "minecraft:potion[minecraft:potion_contents=\"minecraft:swiftness\"]",
            "minecraft:potion",
            "minecraft:glass_bottle",
        ),
        (4, "minecraft:milk_bucket", "minecraft:milk_bucket", "minecraft:bucket"),
    ] {
        live.give(&steve, slot, item).await?;
        steve.until("they have it", |state| state.has(own(slot)) == (full, 1)).await?;
        if slot == 4 {
            live.has_data("entity Steve active_effects[{id:\"minecraft:speed\"}]").await?;
        }
        steve.hold(slot).await?;
        steve.use_item().await?;
        live.has(&steve, slot, &format!("id:\"{empty}\",count:1")).await?;
        steve
            .until(&format!("they have {empty} instead of {full}"), |state| {
                state.has(own(slot)) == (empty, 1) && !is_eating(state)
            })
            .await?;
    }
    live.has_no_data("entity Steve active_effects[0]").await?;
    steve.leave().await;
    Ok(())
}

/// The own inventory has a small grid.
pub async fn craft_without_a_table(live: &Live) -> Result<()> {
    const X: i32 = 6700;
    let grid = |slot: u8| (Type::CraftingInput, 28 + slot);
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 0, "minecraft:oak_log 9").await?;
    let recipe = |item: &str| {
        let state = steve.state();
        let makes = |output| state.item_name(output) == item;
        let found = state.recipes.iter().find(|it| it.tag == "crafting_table" && it.outputs.first().is_some_and(makes));
        found.map(|it| it.net_id).with_context(|| format!("no recipe for {item}"))
    };
    let craft = |recipe_network_id, number_of_requested_crafts| ItemStackRequestAction::CraftRecipe {
        recipe_network_id,
        number_of_requested_crafts,
    };
    let planks = recipe("minecraft:oak_planks")?;
    let table = recipe("minecraft:crafting_table")?;

    steve.open_inventory().await?;
    steve.move_some(1, own(0), grid(3)).await?;
    steve
        .order(|it| {
            it.craft(craft(planks, 1), result("minecraft:oak_planks", 4), 1, &[(grid(3), 1)]);
            it.move_items(4, RESULT, CURSOR);
        })
        .await?;
    // One in each slot
    steve.order(|it| (0..4).for_each(|slot| it.move_items(1, CURSOR, grid(slot)))).await?;
    steve
        .order(|it| {
            let used: Vec<_> = (0..4).map(|slot| (grid(slot), 1)).collect();
            it.craft(craft(table, 1), result("minecraft:crafting_table", 1), 1, &used);
            it.move_items(1, RESULT, own(5));
        })
        .await?;
    live.has(&steve, 5, "id:\"minecraft:crafting_table\",count:1").await?;

    // The whole stack with a shift click
    steve.move_stack(own(0), grid(0)).await?;
    steve
        .order(|it| {
            it.craft(craft(planks, 8), result("minecraft:oak_planks", 4), 8, &[(grid(0), 8)]);
            it.move_items(32, RESULT, own(35));
        })
        .await?;
    live.has(&steve, 35, "id:\"minecraft:oak_planks\",count:32").await?;
    live.has_nothing(&steve, 0).await?;
    // Four stacks make eight tables
    for slot in 0..4 {
        steve.move_some(8, own(35), grid(slot)).await?;
    }
    steve
        .order(|it| {
            let used: Vec<_> = (0..4).map(|slot| (grid(slot), 6)).collect();
            it.craft(craft(table, 6), result("minecraft:crafting_table", 1), 6, &used);
            it.move_items(6, RESULT, own(5));
        })
        .await?;
    live.has(&steve, 5, "id:\"minecraft:crafting_table\",count:7").await?;
    // What is left in the grid comes back
    steve.close_container().await?;
    live.server_says("clear Steve minecraft:oak_planks 0", "Found 8 matching").await?;
    steve
        .until("they have the rest of the planks", |state| {
            let all = (0..36).map(|slot| state.has(own(slot))).filter(|(name, _)| *name == "minecraft:oak_planks");
            all.map(|(_, count)| count).sum::<u16>() == 8
        })
        .await?;
    steve.leave().await;
    Ok(())
}

/// The client opens a written book on its own. The server also tells it to, which must not open it
/// once more.
pub async fn read_a_book(live: &Live) -> Result<()> {
    const X: i32 = 6800;
    let steve = live.join_at("Steve", X, 0).await?;
    let content = "{title:\"Diary\",author:\"Alex\",generation:1,pages:[\"Hello\",\"World\"]}";
    live.give(&steve, 0, &format!("minecraft:written_book[minecraft:written_book_content={content}]")).await?;
    steve.hold(0).await?;
    let since = steve.now();
    for _ in 0..5 {
        steve.use_item().await?;
        sleep(Duration::from_millis(400)).await;
    }
    let opened = steve.packets::<ContainerOpenPacket>(since);
    ensure!(opened.is_empty(), "the book is open twice: {opened:?}");
    steve.leave().await;
    Ok(())
}
