use std::collections::HashSet;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{BlockPickRequestPacket, ContainerType, LevelChunkPacket, RequestChunkRadiusPacket};
use bedrock_protocol_rs::types::Vector3i;
use geyserite_test_harness::client::{chest as slot_of_chest, own, Client, Keeps, Moment, Options, INVENTORY};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};

/// A world that was built before somebody came looks the same to them.
pub async fn chunks(live: &Live) -> Result<()> {
    const X: i32 = 1000;
    let built = [
        ("minecraft:stone", "minecraft:stone"),
        ("minecraft:oak_log[axis=x]", "minecraft:oak_log"),
        ("minecraft:chest", "minecraft:chest"),
        ("minecraft:oak_sign{front_text:{messages:[\"Hello\",\"\",\"\",\"\"]}}", "minecraft:standing_sign"),
        ("minecraft:deepslate_bricks", "minecraft:deepslate_bricks"),
        ("minecraft:glass", "minecraft:glass"),
        ("minecraft:red_bed", "minecraft:bed"),
    ];
    live.command(&format!("forceload add {X} 0 {} 0", X + 15)).await?;
    for (i, (java, _)) in (0..).zip(&built) {
        live.command(&format!("setblock {} {GROUND} 4 {java}", X + 2 * i)).await?;
    }
    // High up is another part of the chunk
    live.command(&format!("fill {X} 300 0 {} 319 15 minecraft:gold_block", X + 15)).await?;
    live.command(&format!("forceload remove {X} 0 {} 0", X + 15)).await?;

    let steve = live.join_at("Steve", X, 0).await?;
    steve
        .until("all chunks near them are there", |state| {
            let (x, z) = (X >> 4, 0);
            (-3..=3).all(|dx| (-3..=3).all(|dz| state.chunks.contains_key(&(x + dx, z + dz))))
        })
        .await?;
    {
        let state = steve.state();
        for (i, (_, bedrock)) in (0..).zip(&built) {
            let block = state.block(X + 2 * i, GROUND, 4);
            ensure!(block == Some(*bedrock), "the chunk has {block:?} instead of {bedrock}");
        }
        for (y, expected) in [
            (-65, None),
            (-64, Some("minecraft:bedrock")),
            (-62, Some("minecraft:dirt")),
            (-61, Some("minecraft:grass_block")),
            (299, Some("minecraft:air")),
            (300, Some("minecraft:gold_block")),
            (319, Some("minecraft:gold_block")),
            (320, None),
        ] {
            let block = state.block(X + 9, y, 9);
            ensure!(block == expected, "the chunk has {block:?} instead of {expected:?} at the height {y}");
        }
        let entity = |id: &str, x: i32| {
            let entities = state.chunks.get(&(x >> 4, 0)).map(|chunk| &chunk.block_entities);
            entities
                .into_iter()
                .flatten()
                .find(|it| it.get_string("id").is_some_and(|it| it == id) && it.get_int("x") == Some(x))
                .with_context(|| format!("the chunk does not have the block entity {id} at {x}"))
        };
        entity("Chest", X + 4)?;
        ensure!(format!("{:?}", entity("Sign", X + 6)?).contains("Hello"), "the sign is empty");
        ensure!(entity("Bed", X + 12)?.get_byte("color") == Some(14), "the bed is not red");
    }
    steve.leave().await;
    Ok(())
}

pub async fn blocks_change(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 1100, 0).await?;
    let (y, z) = (GROUND, 3);
    live.command(&format!("setblock 1100 {y} {z} minecraft:diamond_block")).await?;
    is_block(&steve, (1100, y, z), "minecraft:diamond_block").await?;
    // Many at once are another packet, here over two sections and chunks
    live.command(&format!("fill 1100 {y} 3 1109 {} 5 minecraft:emerald_block", y + 15)).await?;
    for at in [(1100, y, 3), (1109, y + 15, 5), (1103, y + 11, 4), (1104, y + 12, 4)] {
        is_block(&steve, at, "minecraft:emerald_block").await?;
    }
    live.command(&format!("fill 1100 {y} 3 1109 {} 5 minecraft:air", y + 15)).await?;
    is_block(&steve, (1109, y + 15, 5), "minecraft:air").await?;
    live.command(&format!(
        "setblock 1101 {y} {z} minecraft:oak_sign{{front_text:{{messages:[\"Later\",\"\",\"\",\"\"]}}}}"
    ))
    .await?;
    steve
        .until("they can read the new sign", |state| {
            state.block_entities.get(&(1101, y, z)).is_some_and(|sign| format!("{sign:?}").contains("Later"))
        })
        .await?;
    steve.leave().await;
    Ok(())
}

pub async fn break_and_place(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 1200, 0).await?;
    let alex = live.join_at("Alex", 1203, 0).await?;
    live.command(&format!("fill 1200 {GROUND} 2 1201 {GROUND} 2 minecraft:air")).await?;
    live.command(&format!("setblock 1200 {GROUND} 2 minecraft:dirt")).await?;
    is_block(&steve, (1200, GROUND, 2), "minecraft:dirt").await?;
    steve.break_block(1200, GROUND, 2, 18);
    is_block(&alex, (1200, GROUND, 2), "minecraft:air").await?;
    is_block(&steve, (1200, GROUND, 2), "minecraft:air").await?;

    live.command("item replace entity Steve hotbar.0 with minecraft:torch").await?;
    live.command("item replace entity Steve hotbar.1 with minecraft:oak_planks 3").await?;
    steve.until("they have planks", |state| state.slot(INVENTORY, 1).0 == "minecraft:oak_planks").await?;
    steve.hold(1).await?;
    steve.click_block(1201, GROUND - 1, 2).await?;
    is_block(&alex, (1201, GROUND, 2), "minecraft:oak_planks").await?;
    is_block(&steve, (1201, GROUND, 2), "minecraft:oak_planks").await?;
    steve.until("they have two planks left", |state| state.slot(INVENTORY, 1) == ("minecraft:oak_planks", 2)).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

/// The server chooses the slot when somebody picks a block they have, and when they join.
pub async fn slot_of_the_server(live: &Live) -> Result<()> {
    const X: i32 = 1400;
    let steve = live.join_at("Steve", X, 0).await?;
    steve.hold(0).await?;
    live.server_says("data get entity Steve SelectedItemSlot", ": 0").await?;
    // The one that an earlier run placed
    live.paper.run(&format!("setblock {X} {} 2 minecraft:air", GROUND + 1)).await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:gold_block")).await?;
    live.command("item replace entity Steve hotbar.4 with minecraft:gold_block 5").await?;
    is_block(&steve, (X, GROUND, 2), "minecraft:gold_block").await?;
    steve.until("they have gold", |state| state.slot(INVENTORY, 4) == ("minecraft:gold_block", 5)).await?;
    let block_position = Vector3i::new(X, GROUND, 2);
    steve.send(&BlockPickRequestPacket { block_position, add_user_data: false, hotbar_slot: 0 }).await?;
    steve.until("they hold the gold", |state| state.hotbar_slot == 4).await?;
    live.server_says("data get entity Steve SelectedItemSlot", ": 4").await?;
    // The proxy also has to know what is in the hand now
    steve.click_block(X, GROUND, 2).await?;
    is_block(&steve, (X, GROUND + 1, 2), "minecraft:gold_block").await?;
    steve.until("one is placed", |state| state.slot(INVENTORY, 4) == ("minecraft:gold_block", 4)).await?;
    steve.leave().await;

    live.nobody_is_online().await?;
    let steve = live.join("Steve").await?;
    steve.until("they still hold the gold", |state| state.hotbar_slot == 4).await?;
    steve.leave().await;
    Ok(())
}

pub async fn chest(live: &Live) -> Result<()> {
    const X: i32 = 1300;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:chest")).await?;
    live.command(&format!("item replace block {X} {GROUND} 2 container.4 with minecraft:apple 7")).await?;
    live.command("item replace entity Steve hotbar.3 with minecraft:bread 2").await?;
    is_block(&steve, (X, GROUND, 2), "minecraft:chest").await?;
    steve.until("they have bread", |state| state.slot(INVENTORY, 3) == ("minecraft:bread", 2)).await?;

    let chest = open_chest(&steve, X, 2).await?;
    steve.until("they see the apples", |state| state.slot(chest, 4) == ("minecraft:apple", 7)).await?;
    ensure!(steve.state().slot(chest, 0).0 == "minecraft:air", "an empty slot of the chest has something");

    steve.move_stack(slot_of_chest(4), own(12)).await?;
    steve.move_stack(own(3), slot_of_chest(26)).await?;
    for data in [
        "entity Steve Inventory[{Slot:12b,id:\"minecraft:apple\",count:7}]".to_owned(),
        format!("block {X} {GROUND} 2 Items[{{Slot:26b,id:\"minecraft:bread\",count:2}}]"),
    ] {
        live.server_says(&format!("execute if data {data}"), "Test passed").await?;
    }
    steve.close_container().await?;

    let chest = open_chest(&steve, X, 2).await?;
    steve.until("the bread is in the chest", |state| state.slot(chest, 26) == ("minecraft:bread", 2)).await?;
    steve.until("the apples are not", |state| state.slot(chest, 4).0 == "minecraft:air").await?;
    steve.close_container().await?;
    steve.leave().await;
    Ok(())
}

async fn open_chest(client: &Client, x: i32, z: i32) -> Result<u32> {
    client.click_block(x, GROUND, z).await?;
    client
        .until("the chest is open", |state| {
            state.open_container.as_ref().is_some_and(|it| it.container_type == ContainerType::Container)
        })
        .await?;
    let id = client.state().open_container.as_ref().context("the chest closed again")?.id;
    Ok(u32::try_from(id)?)
}

pub async fn death(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 1400, 0).await?;
    let alex = live.join_at("Alex", 1402, 0).await?;
    live.command(&format!("spawnpoint Steve 1410 {GROUND} 0")).await?;
    live.command("give Steve minecraft:bone 4").await?;
    steve.until("they have bones", |state| state.slot(INVENTORY, 0) == ("minecraft:bone", 4)).await?;
    live.command("kill Steve").await?;
    steve.until("they are dead", |state| state.attributes.get("minecraft:health") == Some(&0.0)).await?;
    alex.until("they see the bones of Steve", |state| {
        state.entities_of("minecraft:item").any(|item| state.item_name(&item.hand) == "minecraft:bone")
    })
    .await?;

    steve.respawn().await?;
    steve.until("they are at their spawn", |state| (state.feet().x - 1410.5).abs() < 2.0).await?;
    steve.until("they have full health", |state| state.attributes.get("minecraft:health") == Some(&20.0)).await?;
    steve.until("they have nothing", |state| state.slot(INVENTORY, 0).0 == "minecraft:air").await?;
    alex.until("Steve is back", |state| state.player("Steve").is_some_and(|it| (it.position.x - 1410.5).abs() < 2.0))
        .await?;
    // They can move, so the server does not wait for anything
    let to = steve.state().feet().x + 2.0;
    steve.walk_to(to, 0.5).await?;
    live.server_says("data get entity Steve Pos", &format!("[{to:.1}")).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn dimensions(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 1500, 0).await?;
    for (id, dimension) in [(1, "minecraft:the_nether"), (2, "minecraft:the_end")] {
        let run = format!("execute in {dimension} run");
        live.command(&format!("{run} forceload add 1496 0 1504 8")).await?;
        // A new world has to generate it first
        for x in [1496, 1504] {
            live.server_says(&format!("execute in {dimension} if loaded {x} 99 0"), "Test passed").await?;
        }
        live.command(&format!("{run} fill 1496 99 0 1504 99 8 minecraft:quartz_block")).await?;
        live.command(&format!("{run} fill 1496 100 0 1504 103 8 minecraft:air")).await?;
        for round in 1..=2 {
            live.command(&format!("{run} tp Steve 1500.5 100 0.5")).await?;
            steve
                .until(&format!("they are in {dimension}, for the time {round}"), |state| is_at(state, id, 100.0))
                .await?;
            is_block(&steve, (1500, 99, 0), "minecraft:quartz_block").await?;
            steve.walk_to(1502.5, 3.5).await?;
            live.server_says("data get entity Steve Pos", "[1502.5").await?;
            live.command(&format!("execute in minecraft:overworld run tp Steve 1500.5 {GROUND} 0.5")).await?;
            steve.until("they are back in the overworld", |state| is_at(state, 0, GROUND as f32)).await?;
            is_block(&steve, (1500, GROUND - 1, 0), "minecraft:grass_block").await?;
        }
        live.command(&format!("{run} forceload remove 1496 0 1504 8")).await?;
    }
    steve.leave().await;
    Ok(())
}

fn is_at(state: &geyserite_test_harness::client::ClientState, dimension: i32, y: f32) -> bool {
    let at = state.feet();
    state.dimension == dimension
        && !state.changes_dimension
        && (at.x - 1500.5).abs() < 0.1
        && (at.y - y).abs() < 0.1
        && (at.z - 0.5).abs() < 0.1
}

pub async fn long_teleports(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 1600, 0).await?;
    for (x, z) in [(20_000, -20_000), (-20_000, 5), (1_000_000, 1_000_000), (1600, 0)] {
        live.teleport(&steve, x, GROUND, z).await?;
        is_block(&steve, (x, GROUND - 1, z), "minecraft:grass_block").await?;
        steve.walk_to(x as f32 + 1.5, z as f32 + 0.5).await?;
        live.server_says("data get entity Steve Pos", &format!("[{:.1}", f64::from(x) + 1.5)).await?;
    }
    // One right after the other
    for x in (1700..2500).step_by(100) {
        live.command(&format!("tp Steve {x}.5 {GROUND} 0.5")).await?;
    }
    steve.until("they are at the last place", |state| (state.feet().x - 2400.5).abs() < 0.1).await?;
    steve.walk_to(2402.5, 0.5).await?;
    live.server_says("data get entity Steve Pos", "[2402.5").await?;
    steve.leave().await;
    Ok(())
}

async fn is_block(client: &Client, (x, y, z): (i32, i32, i32), block: &str) -> Result<()> {
    client.until(&format!("there is {block} at {x} {y} {z}"), |state| state.block(x, y, z) == Some(block)).await
}

/// Somebody changes how far they want to see while they play. The server lets them see 4 chunks.
pub async fn view_distance(live: &Live) -> Result<()> {
    const X: i32 = 4400;
    const FAR: i32 = 9200;
    let options = Options { keeps: Keeps::Everything, ..live.options() };
    let steve = live.join_at_with("Steve", &options, X, 0).await?;
    let near = |x: i32, distance: i32| {
        let around = move || -distance..=distance;
        around().flat_map(move |dx| around().map(move |dz| ((x >> 4) + dx, dz)))
    };
    steve.until("all chunks are there", |state| near(X, 4).all(|it| state.chunks.contains_key(&it))).await?;
    let gets = |since: Moment| {
        let chunks: HashSet<_> =
            steve.packets::<LevelChunkPacket>(since).iter().map(|it| (it.chunk_x, it.chunk_z)).collect();
        chunks
    };
    steve.send(&RequestChunkRadiusPacket { radius: 2, max_radius: 16 }).await?;
    // The server forgets what is too far away
    sleep(Duration::from_secs(1)).await;
    let since = steve.now();
    steve.send(&RequestChunkRadiusPacket { radius: 12, max_radius: 16 }).await?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !near(X, 4).filter(|it| !near(X, 3).any(|near| near == *it)).all(|it| gets(since).contains(&it)) {
        ensure!(Instant::now() < deadline, "the client only gets {:?}", gets(since));
        sleep(Duration::from_millis(100)).await;
    }

    // It is still right after a long way, also when both happen at once
    steve.send(&RequestChunkRadiusPacket { radius: 2, max_radius: 16 }).await?;
    steve.send(&RequestChunkRadiusPacket { radius: 8, max_radius: 16 }).await?;
    live.teleport(&steve, FAR, GROUND, 0).await?;
    steve.until("all chunks there are known", |state| near(FAR, 4).all(|it| state.chunks.contains_key(&it))).await?;
    steve.leave().await;
    Ok(())
}
