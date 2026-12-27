//! Windows that only store items, or work on them without the player

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    BlockPos, ContainerOpenPacket, ContainerType, EntityLinkType, PlayerAuthInputData, PlayerAuthInputPacket,
    SetEntityLinkPacket, ToggleCrafterSlotRequestPacket,
};
use bedrock_protocol_rs::types::ContainerSlotType as Type;
use geyserite_test_harness::client::{chest, own, Client, ClientState, EntityClick, Slot, CURSOR};

use crate::live::{Live, GROUND};

/// One item for every row, and one for the last slot
const ITEMS: [(&str, u8); 7] = [
    ("minecraft:stone", 10),
    ("minecraft:dirt", 11),
    ("minecraft:oak_planks", 12),
    ("minecraft:apple", 13),
    ("minecraft:stick", 14),
    ("minecraft:string", 15),
    ("minecraft:diamond", 16),
];
const PLACES: [u8; 7] = [0, 10, 20, 30, 40, 50, 53];

pub async fn double_chest(live: &Live) -> Result<()> {
    const X: i32 = 7000;
    let steve = live.join_at("Steve", X, 0).await?;
    place_double_chest(live, &steve, X).await?;
    for (slot, (item, count)) in (0..).zip(ITEMS) {
        live.give(&steve, slot, &format!("{item} {count}")).await?;
    }

    live.open_again(&steve, X, ContainerType::Container).await?;
    has_size(&steve, 54).await?;
    let at = steve.state().open_container.clone().context("nothing is open")?;
    ensure!(at.block_position_x == X, "the client shows the chest at {}", at.block_position_x);
    for (from, to) in (0..).zip(PLACES) {
        steve.move_stack(own(from), chest(to)).await?;
    }
    for (slot, (item, count)) in PLACES.into_iter().zip(ITEMS) {
        live.has_data(&in_double_chest(X, slot, item, count)).await?;
    }
    // Within the last row, with the cursor and with a key
    steve.order(|it| it.move_items(16, chest(53), CURSOR)).await?;
    steve.order(|it| it.swap(CURSOR, chest(50))).await?;
    steve.order(|it| it.move_items(15, CURSOR, chest(53))).await?;
    live.has_data(&in_double_chest(X, 50, "minecraft:diamond", 16)).await?;
    live.has_data(&in_double_chest(X, 53, "minecraft:string", 15)).await?;
    steve.order(|it| it.swap(chest(53), own(8))).await?;
    live.has(&steve, 8, "id:\"minecraft:string\",count:15").await?;
    live.has_no_data(&format!("block {X} {GROUND} 2 Items[{{Slot:26b}}]")).await?;
    // Shift clicks in both directions
    steve.order(|it| it.move_items(16, chest(50), own(35))).await?;
    live.has(&steve, 35, "id:\"minecraft:diamond\",count:16").await?;
    steve.order(|it| it.move_items(15, own(8), chest(1))).await?;
    live.has_data(&in_double_chest(X, 1, "minecraft:string", 15)).await?;
    steve.order(|it| it.move_items(6, chest(40), own(9))).await?;
    live.has(&steve, 9, "id:\"minecraft:stick\",count:6").await?;
    live.has_data(&in_double_chest(X, 40, "minecraft:stick", 8)).await?;

    // The other half shows the same
    let before = known(&steve.state(), 54);
    steve.close_container().await?;
    live.open_again(&steve, X + 1, ContainerType::Container).await?;
    steve.until("they see the same from the other half", |state| known(state, 54) == before).await?;
    steve.move_stack(own(35), chest(53)).await?;
    live.has_data(&in_double_chest(X, 53, "minecraft:diamond", 16)).await?;
    steve.close_container().await?;
    ensure!(steve.state().block(X, GROUND, 2) == Some("minecraft:chest"), "the chest is gone");

    // Somebody else changes it while it is open
    live.open_again(&steve, X, ContainerType::Container).await?;
    live.command(&format!("item replace block {X} {GROUND} 2 container.25 with minecraft:egg 5")).await?;
    steve.until("they see the eggs", |state| state.has(chest(52)) == ("minecraft:egg", 5)).await?;
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

/// Like the menu of a plugin. The player has already left the chest when the window comes, so the
/// proxy can't use it and shows another one near them.
pub async fn six_rows_without_a_block(live: &Live) -> Result<()> {
    const X: i32 = 7100;
    let steve = live.join_at("Steve", X, 0).await?;
    place_double_chest(live, &steve, X).await?;
    live.command(&format!("item replace block {X} {GROUND} 2 container.26 with minecraft:egg 5")).await?;
    live.give(&steve, 0, "minecraft:stone 10").await?;

    let since = steve.now();
    let click = steve.click_block(X, GROUND, 2);
    let walk = async {
        let position = {
            let mut state = steve.state();
            state.position.x -= 2.5;
            (state.position.x, state.position.y, state.position.z)
        };
        let input_data = [PlayerAuthInputData::VerticalCollision].into();
        steve.send(&PlayerAuthInputPacket { position, input_data, ..PlayerAuthInputPacket::new() }).await
    };
    // The click is sent first, and the answer of the server takes longer than the step
    tokio::try_join!(click, walk)?;
    let open = steve
        .packet::<ContainerOpenPacket>(since, "a window opens", |it| it.container_type == ContainerType::Container)
        .await?;
    let place = (open.block_position_x, open.block_position_y, open.block_position_z);
    ensure!(place.1 != GROUND, "it uses the real chest at {place:?}");
    has_size(&steve, 54).await?;
    {
        let state = steve.state();
        for (here, pair) in [(place.0, place.0 + 1), (place.0 + 1, place.0)] {
            ensure!(state.block(here, place.1, place.2) == Some("minecraft:chest"), "there is no chest at {here}");
            let nbt = state.block_entities.get(&(here, place.1, place.2)).context("no data of the chest")?;
            ensure!(
                (nbt.get_int("pairx"), nbt.get_int("pairz")) == (Some(pair), Some(place.2)),
                "it is single: {nbt:?}"
            );
        }
    }
    steve.until("they see the last slot", |state| state.has(chest(53)) == ("minecraft:egg", 5)).await?;
    steve.move_stack(chest(53), own(1)).await?;
    live.has(&steve, 1, "id:\"minecraft:egg\",count:5").await?;
    steve.move_stack(own(0), chest(45)).await?;
    live.has_data(&in_double_chest(X, 45, "minecraft:stone", 10)).await?;
    steve.order(|it| it.move_items(4, chest(45), own(35))).await?;
    live.has(&steve, 35, "id:\"minecraft:stone\",count:4").await?;

    steve.close_container().await?;
    steve
        .until("the chest near them is gone", |state| {
            [0, 1].iter().all(|x| state.block(place.0 + x, place.1, place.2) == Some("minecraft:air"))
        })
        .await?;
    // And the real one still opens
    live.teleport(&steve, X, GROUND, 0).await?;
    let since = steve.now();
    live.open_again(&steve, X, ContainerType::Container).await?;
    let open = steve.packet::<ContainerOpenPacket>(since, "the chest opens", |_| true).await?;
    ensure!(open.block_position_y == GROUND, "it is not the chest that opens");
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

pub async fn storage_blocks(live: &Live) -> Result<()> {
    const X: i32 = 7200;
    let steve = live.join_at("Steve", X, 0).await?;
    for (block, window, container, size) in [
        ("barrel", ContainerType::Container, Type::Barrel, 27),
        ("shulker_box", ContainerType::Container, Type::ShulkerBox, 27),
        ("hopper", ContainerType::Hopper, Type::LevelEntity, 5),
        ("dispenser", ContainerType::Dispenser, Type::LevelEntity, 9),
        ("dropper", ContainerType::Dropper, Type::LevelEntity, 9),
    ] {
        let all = async {
            live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
            // Or they click on the new block while they still see the last one
            steve.until("the last block is gone", |state| state.block(X, GROUND, 2) == Some("minecraft:air")).await?;
            live.command("clear Steve").await?;
            live.give(&steve, 0, "minecraft:shulker_box").await?;
            live.open(&steve, X, block, window).await?;
            has_size(&steve, size).await?;
            let last = (container, size as u8 - 1);
            moves_items(live, &steve, &format!("block {X} {GROUND} 2"), [((container, 0), 0), (last, last.1)]).await?;
            if block == "shulker_box" {
                // The proxy lets them, as in Java, and the server leaves it at the cursor
                steve.order(|it| it.move_items(1, own(0), last)).await?;
                steve
                    .until("they still have the box", |state| state.has(CURSOR).1 == 1 && state.has(last).1 == 0)
                    .await?;
                steve.order(|it| it.move_items(1, CURSOR, own(0))).await?;
                live.has(&steve, 0, "id:\"minecraft:shulker_box\"").await?;
            }
            let before = known(&steve.state(), size);
            steve.close_container().await?;
            live.open_again(&steve, X, window).await?;
            steve.until("they see the same as before", |state| known(state, size) == before).await?;
            steve.close_container().await
        };
        all.await.with_context(|| block.to_owned())?;
    }
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    steve.leave().await;
    Ok(())
}

pub async fn crafter(live: &Live) -> Result<()> {
    const X: i32 = 7300;
    let place = (X, GROUND, 2);
    let (steve, alex) = (live.join_at("Steve", X, 0).await?, live.join_at("Alex", X + 1, 0).await?);
    live.command(&format!("fill {X} {GROUND} 2 {} {GROUND} 3 minecraft:air", X + 1)).await?;
    live.give(&steve, 0, "minecraft:oak_planks 8").await?;
    live.open(&steve, X, "crafter[orientation=up_north]", ContainerType::Crafter).await?;
    live.open_again(&alex, X, ContainerType::Crafter).await?;
    moves_items(live, &steve, &format!("block {X} {GROUND} 2"), [(chest(0), 0), (chest(8), 8)]).await?;

    let disabled = |slots: i16| {
        move |state: &ClientState| {
            state.block_entities.get(&place).is_some_and(|it| it.get_short("disabled_slots") == Some(slots))
        }
    };
    let toggle = |slot, disabled| {
        let block_position = BlockPos { x: X, y: GROUND, z: 2 };
        ToggleCrafterSlotRequestPacket { block_position, slot, disabled }
    };
    steve.send(&toggle(4, true)).await?;
    live.has_data(&format!("block {X} {GROUND} 2 {{disabled_slots:[I;4]}}")).await?;
    steve.send(&toggle(8, true)).await?;
    live.has_data(&format!("block {X} {GROUND} 2 {{disabled_slots:[I;4,8]}}")).await?;
    for client in [&steve, &alex] {
        client.until("two slots are off", disabled(1 << 4 | 1 << 8)).await?;
    }
    steve.send(&toggle(8, false)).await?;
    live.has_data(&format!("block {X} {GROUND} 2 {{disabled_slots:[I;4]}}")).await?;
    for client in [&steve, &alex] {
        client.until("one slot is off", disabled(1 << 4)).await?;
    }

    // Two planks above each other are sticks
    steve.move_some(1, own(0), chest(0)).await?;
    steve.move_some(1, own(0), chest(3)).await?;
    let result = |state: &ClientState| {
        let id = state.open_container.as_ref().map(|open| open.id as u32);
        id.map(|id| state.slot(id, 50)).map(|(name, count)| (name.to_owned(), count))
    };
    steve.until("they see what it makes", |state| result(state) == Some(("minecraft:stick".to_owned(), 4))).await?;
    alex.until("Alex sees the planks", |state| state.has(chest(3)) == ("minecraft:oak_planks", 1)).await?;
    live.command(&format!("setblock {} {GROUND} 2 minecraft:redstone_block", X + 1)).await?;
    steve
        .until("it is powered", |state| {
            state.block_entities.get(&place).and_then(|it| it.get_int("crafting_ticks_remaining")) > Some(0)
        })
        .await?;
    let sticks = format!("execute positioned {X} {GROUND} 2 if entity @e[type=item,distance=..8,nbt={{Item:{{id:\"minecraft:stick\"}}}}]");
    // It throws them on the players, who may already have them
    let made = live.server_says(&sticks, "Test passed").await;
    if made.is_err() {
        live.has_data("entity Steve Inventory[{id:\"minecraft:stick\",count:4}]").await?;
    }
    steve.until("the planks are used up", |state| state.has(chest(0)).1 == 0 && state.has(chest(3)).1 == 0).await?;
    live.command(&format!("setblock {} {GROUND} 2 minecraft:air", X + 1)).await?;
    steve
        .until("it is not powered", |state| {
            state.block_entities.get(&place).and_then(|it| it.get_int("crafting_ticks_remaining")) == Some(0)
        })
        .await?;
    steve.close_container().await?;
    alex.close_container().await?;
    // The slot is still off for whoever opens it next
    live.open_again(&steve, X, ContainerType::Crafter).await?;
    steve.until("one slot is off", disabled(1 << 4)).await?;
    steve.close_container().await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    let _ = live.command(&format!("execute positioned {X} {GROUND} 0 run kill @e[type=item,distance=..10]")).await;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn donkey(live: &Live) -> Result<()> {
    mount_with_chest(live, 7400, "donkey", "", ("saddle", "saddle")).await
}

/// The chest of the strongest ones is as big as that of a donkey.
pub async fn llama(live: &Live) -> Result<()> {
    mount_with_chest(live, 7450, "llama", ",Strength:5", ("red_carpet", "body")).await
}

async fn mount_with_chest(live: &Live, x: i32, name: &str, data: &str, (item, place): (&str, &str)) -> Result<()> {
    const EQUIPMENT: Slot = (Type::HorseEquip, 0);
    let steve = live.join_at("Steve", x, 0).await?;
    live.paper.run(&format!("kill @e[type={name},tag=live]")).await?;
    live.give(&steve, 2, &format!("minecraft:{item}")).await?;
    let tame = format!("{{Tags:[\"live\"],Tame:1b,NoAI:1b,ChestedHorse:1b{data}}}");
    live.command(&format!("summon minecraft:{name} {x}.5 {GROUND} 2.5 {tame}")).await?;
    let mount = format!("minecraft:{name}");
    steve.until("they see it", |state| state.entities_of(&mount).next().is_some()).await?;
    let id = steve.state().entities.iter().find(|(_, it)| it.identifier == mount).map(|(id, _)| *id);
    steve.hold(8).await?;
    let since = steve.now();
    steve.click_entity(id.context("it is gone")?, EntityClick::Interact).await?;
    steve
        .packet::<SetEntityLinkPacket>(since, "they sit on it", |it| it.entity_link.link_type != EntityLinkType::Remove)
        .await?;

    steve.open_inventory().await?;
    let window = steve.state().open_container.clone().context("nothing is open")?;
    ensure!(window.container_type == ContainerType::Horse, "{:?} is open", window.container_type);
    has_size(&steve, 16).await?;
    let data = format!("entity @e[type=minecraft:{name},tag=live,limit=1]");
    steve.move_stack(own(2), EQUIPMENT).await?;
    live.has_data(&format!("{data} equipment.{place}{{id:\"minecraft:{item}\"}}")).await?;
    // The equipment is slot 0 for the client, so the chest begins with 1
    moves_items(live, &steve, &data, [(chest(1), 0), (chest(15), 14)]).await?;
    steve.move_stack(EQUIPMENT, own(2)).await?;
    live.has(&steve, 2, &format!("id:\"minecraft:{item}\"")).await?;
    live.has_no_data(&format!("{data} equipment.{place}")).await?;
    let before = known(&steve.state(), 16);
    steve.close_container().await?;
    steve.open_inventory().await?;
    steve.until("they see the same as before", |state| known(state, 16) == before).await?;
    steve.close_container().await?;
    live.command("ride Steve dismount").await?;
    live.command(&format!("kill @e[type={name},tag=live]")).await?;
    steve.leave().await;
    Ok(())
}

pub async fn furnaces(live: &Live) -> Result<()> {
    const X: i32 = 7500;
    const FUEL: Slot = (Type::FurnaceFuel, 1);
    const OUTPUT: Slot = (Type::FurnaceResult, 2);
    let steve = live.join_at("Steve", X, 0).await?;
    let data = format!("block {X} {GROUND} 2");
    // Gold gives one point of experience for every piece, a steak only a part of one
    for (block, window, input, item, product, almost_done, experience) in [
        ("furnace", ContainerType::Furnace, Type::FurnaceIngredient, "raw_gold", "gold_ingot", 190, Some(2)),
        (
            "blast_furnace",
            ContainerType::BlastFurnace,
            Type::BlastFurnaceIngredient,
            "raw_gold",
            "gold_ingot",
            90,
            Some(2),
        ),
        ("smoker", ContainerType::Smoker, Type::SmokerIngredient, "beef", "cooked_beef", 90, None),
    ] {
        let input = (input, 0);
        let all = async {
            live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
            live.command("clear Steve").await?;
            live.command("experience set Steve 0 levels").await?;
            live.command("experience set Steve 0 points").await?;
            live.give(&steve, 0, &format!("minecraft:{item} 3")).await?;
            live.give(&steve, 1, "minecraft:coal 2").await?;
            live.open(&steve, X, block, window).await?;
            steve.move_some(2, own(0), input).await?;
            steve.move_stack(own(1), FUEL).await?;
            live.has_data(&format!("{data} Items[{{Slot:1b,id:\"minecraft:coal\",count:1}}]")).await?;
            steve
                .until("one piece of coal burns", |state| state.has(FUEL).1 == 1 && !state.window_data.is_empty())
                .await?;
            for left in [1, 0] {
                live.command(&format!("data merge {data} {{cooking_time_spent:{almost_done}s}}")).await?;
                steve.until("a piece is ready", |state| state.has(input).1 == left).await?;
            }
            let product = format!("minecraft:{product}");
            steve.until("they see both", |state| state.has(OUTPUT) == (product.as_str(), 2)).await?;
            steve.move_stack(OUTPUT, own(5)).await?;
            live.has(&steve, 5, &format!("id:\"{product}\",count:2")).await?;
            if let Some(points) = experience {
                live.server_says("experience query Steve points", &format!("{points} experience points")).await?;
            }
            // Nothing fits into the place of the result. The proxy lets them try, as in Java,
            // and the server leaves it at the cursor.
            steve.order(|it| it.move_items(1, own(0), OUTPUT)).await?;
            steve
                .until("they still have the last piece", |state| state.has(CURSOR).1 == 1 && state.has(OUTPUT).1 == 0)
                .await?;
            steve.order(|it| it.move_items(1, CURSOR, own(0))).await?;
            steve.move_stack(FUEL, own(1)).await?;
            steve.close_container().await?;
            live.has(&steve, 0, &format!("id:\"minecraft:{item}\",count:1")).await?;
            live.has(&steve, 1, "id:\"minecraft:coal\",count:1").await
        };
        all.await.with_context(|| block.to_owned())?;
    }
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    steve.leave().await;
    Ok(())
}

/// Moves items into two slots and out again, with the cursor and with shift clicks.
async fn moves_items(live: &Live, client: &Client, data: &str, slots: [(Slot, u8); 2]) -> Result<()> {
    live.give(client, 4, "minecraft:cobblestone 9").await?;
    live.give(client, 5, "minecraft:bread 7").await?;
    let [(first, first_on_java), (last, last_on_java)] = slots;
    let inside = |slot: u8, item: &str, count: u8| {
        format!("{data} Items[{{Slot:{slot}b,id:\"minecraft:{item}\",count:{count}}}]")
    };
    client.move_stack(own(4), first).await?;
    live.has_data(&inside(first_on_java, "cobblestone", 9)).await?;
    live.has_nothing(client, 4).await?;
    client.order(|it| it.move_items(7, own(5), last)).await?;
    live.has_data(&inside(last_on_java, "bread", 7)).await?;

    client.order(|it| it.swap(first, last)).await?;
    live.has_data(&inside(first_on_java, "bread", 7)).await?;
    live.has_data(&inside(last_on_java, "cobblestone", 9)).await?;
    client.order(|it| it.move_items(7, first, own(35))).await?;
    live.has(client, 35, "id:\"minecraft:bread\",count:7").await?;
    client.move_some(4, last, own(9)).await?;
    live.has(client, 9, "id:\"minecraft:cobblestone\",count:4").await?;
    live.has_data(&inside(last_on_java, "cobblestone", 5)).await?;
    live.has_no_data(&format!("{data} Items[{{Slot:{first_on_java}b}}]")).await?;
    client.move_stack(last, own(9)).await?;
    live.has(client, 9, "id:\"minecraft:cobblestone\",count:9").await?;
    live.has_no_data(&format!("{data} Items[0]")).await
}

async fn has_size(client: &Client, slots: usize) -> Result<()> {
    let size = |state: &ClientState| {
        let id = state.open_container.as_ref()?.id as u32;
        state.containers.get(&id).map(Vec::len)
    };
    client.until(&format!("they see {slots} slots"), |state| size(state) == Some(slots)).await
}

/// The slots of the player and of the open window
fn known(state: &ClientState, size: usize) -> Vec<(String, u16)> {
    let slots = (0..36).map(own).chain((0..size as u8).map(chest));
    slots.map(|slot| state.has(slot)).map(|(name, count)| (name.to_owned(), count)).collect()
}

async fn place_double_chest(live: &Live, client: &Client, x: i32) -> Result<()> {
    live.command(&format!("fill {x} {GROUND} 2 {} {GROUND} 2 minecraft:air", x + 1)).await?;
    for (x, half) in [(x, "left"), (x + 1, "right")] {
        live.command(&format!("setblock {x} {GROUND} 2 minecraft:chest[facing=north,type={half}]")).await?;
    }
    live.server_says(&format!("execute if block {x} {GROUND} 2 minecraft:chest[type=left]"), "Test passed").await?;
    client
        .until("they see the chest", |state| {
            [x, x + 1].iter().all(|x| state.block(*x, GROUND, 2) == Some("minecraft:chest"))
        })
        .await
}

/// The first three rows are in the right half.
fn in_double_chest(x: i32, slot: u8, item: &str, count: u8) -> String {
    let (x, slot) = if slot < 27 { (x + 1, slot) } else { (x, slot - 27) };
    format!("block {x} {GROUND} 2 Items[{{Slot:{slot}b,id:\"{item}\",count:{count}}}]")
}
