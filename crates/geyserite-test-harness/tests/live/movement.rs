//! Players with a real body. Neither the server nor the proxy may send them back while they do what
//! every player does.

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    EmotePacket, MovePlayerPacket, PlayerActionPacket, PlayerActionType, PlayerAuthInputData, SetEntityMotionPacket,
    TextPacket, TextType,
};
use bedrock_protocol_rs::types::{EntityFlag, Vector3f};
use geyserite_test_harness::client::{Client, ClientState, Keys, Moment, Shape};

use crate::live::{Live, GROUND};

const FLOOR: f32 = GROUND as f32;
const SOUTH: f32 = 0.0;

/// A wind charge and TNT push a player, who flies and lands like the server expects it.
pub async fn impulses(live: &Live) -> Result<()> {
    const X: i32 = 4000;
    let steve = arrive(live, X).await?;
    live.command("effect give Steve minecraft:resistance 60 4 true").await?;

    for (what, entity, up, back) in [
        ("wind_charge", format!("{X}.5 {}.5 1.5 {{Motion:[0.0,-1.0,0.0]}}", GROUND + 1), 0.5, 0.2),
        ("tnt", format!("{X}.5 {GROUND} 2.0 {{fuse:1}}"), 0.1, 1.0),
    ] {
        whole_ground(live, X).await?;
        live.teleport(&steve, X, GROUND, 0).await?;
        let since = steve.now();
        reset_height(&steve);
        live.command(&format!("summon minecraft:{what} {entity}")).await?;
        let own_id = steve.state().runtime_id;
        let pushed = steve
            .packet::<SetEntityMotionPacket>(since, &format!("the {what} pushes them"), |it| {
                it.runtime_entity_id == own_id
            })
            .await?;
        ensure!(pushed.motion.y > 0.1, "the {what} pushes them with {:?}", pushed.motion);
        lands(&steve).await?;
        let height = highest(&steve) - FLOOR;
        let pushes: Vec<_> = steve.packets::<SetEntityMotionPacket>(since).iter().map(|it| it.motion).collect();
        let distance = 0.5 - steve.state().feet().z;
        ensure!(
            height > up && distance > back,
            "the {what} only pushed them {height} blocks up and {distance} back with {pushes:?}"
        );
        is_where_the_server_thinks(live, &steve).await?;
        stayed(&steve, since)?;
    }

    // Two at once add up
    whole_ground(live, X).await?;
    live.teleport(&steve, X, GROUND, 0).await?;
    let since = steve.now();
    let one = format!("summon minecraft:wind_charge {X}.5 {}.5 0.5 {{Motion:[0.0,-1.0,0.0]}}", GROUND + 1);
    live.command(&format!("execute run {one}")).await?;
    let pushed = steve.packet::<SetEntityMotionPacket>(since, "they are pushed", |_| true).await?;
    ensure!(pushed.motion.y > 0.1, "the wind charge pushes them with {:?}", pushed.motion);
    lands(&steve).await?;
    is_where_the_server_thinks(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// Without the crater of the TNT
async fn whole_ground(live: &Live, x: i32) -> Result<()> {
    live.paper.run(&format!("fill {} {} -8 {} {} 8 minecraft:stone", x - 8, GROUND - 3, x + 8, GROUND - 1)).await?;
    Ok(())
}

/// The server ignores what a client does until it confirms the last teleport.
pub async fn quick_teleports(live: &Live) -> Result<()> {
    const X: i32 = 4100;
    let steve = arrive(live, X).await?;
    for round in 1..=4 {
        let since = steve.now();
        for i in 1..=20 {
            live.command(&format!("tp Steve {}.5 {GROUND} {}.5", X + 3 * i, i % 3)).await?;
        }
        steve
            .until("they are at the last place", |state| (state.feet().x - (X + 60) as f32 - 0.5).abs() < 0.01)
            .await?;
        walk(&steve, SOUTH, 15).await?;
        ensure!(steve.state().feet().z > 4.0, "they only walked to {}", steve.state().feet().z);
        is_where_the_server_thinks(live, &steve).await?;
        // Long enough to be sent back
        walk(&steve, 180.0, 10).await?;
        let teleports = own_teleports(&steve, since);
        ensure!(
            teleports.len() == 20,
            "they were teleported {} times in the round {round}: {teleports:?}",
            teleports.len()
        );
        is_where_the_server_thinks(live, &steve).await?;
        live.teleport(&steve, X, GROUND, 0).await?;
    }

    // Bedrock does nothing for a teleport to where the player already is
    for _ in 0..3 {
        live.command("execute as Steve at @s run tp @s ~ ~ ~").await?;
    }
    walk(&steve, SOUTH, 10).await?;
    is_where_the_server_thinks(live, &steve).await?;

    // While they fall and with a turn
    live.command(&format!("tp Steve {X}.5 {} 0.5 90 30", GROUND + 6)).await?;
    steve.press(Keys::NONE, 5).await?;
    live.command("execute as Steve at @s run tp @s ~ ~2 ~ ~90 ~").await?;
    steve.press(Keys::NONE, 5).await?;
    lands(&steve).await?;
    is_where_the_server_thinks(live, &steve).await?;
    let yaw = steve.state().yaw.rem_euclid(360.0);
    ensure!((yaw - 180.0).abs() < 0.1, "they look to {yaw}");
    steve.leave().await;
    Ok(())
}

/// Somebody who never says that they received the teleport stays where the server put them, but in the game.
pub async fn no_answers(live: &Live) -> Result<()> {
    const X: i32 = 4150;
    let steve = arrive(live, X).await?;
    steve.hold_answers_back();
    let since = steve.now();
    live.teleport(&steve, X + 5, GROUND, 0).await?;
    // Java never repeats a teleport and nobody is kicked for it
    for _ in 0..4 {
        walk(&steve, SOUTH, 25).await?;
        let there = live.position("Steve").await?;
        ensure!(there == [f64::from(X) + 5.5, f64::from(GROUND), 0.5], "the server moved them to {there:?}");
    }
    let count = teleports(&steve, since);
    ensure!(count == 1, "they were teleported {count} times");

    let answers = steve.answer().await?;
    ensure!(answers == 1, "they had to answer {answers} times for a teleport");
    // The server now hears where they went meanwhile, which is too far for a tick
    steve.until("they are sent back", |state| state.feet().z < 2.0).await?;
    let since = steve.now();
    walk(&steve, SOUTH, 30).await?;
    stayed(&steve, since)?;
    is_where_the_server_thinks(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn bed(live: &Live) -> Result<()> {
    const X: i32 = 4200;
    let steve = arrive(live, X).await?;
    live.command("time set noon").await?;
    for (part, z) in [("foot", 2), ("head", 3)] {
        live.command(&format!("setblock {X} {GROUND} {z} minecraft:white_bed[facing=south,part={part}]")).await?;
    }
    // Both halves, as blocks that change in the same tick come in any order
    steve
        .until("they see the bed", |state| {
            [2, 3].into_iter().all(|z| state.block(X, GROUND, z) == Some("minecraft:bed"))
        })
        .await?;
    let since = steve.now();
    steve.press(Keys::NONE, 5).await?;
    steve.click_block(X, GROUND, 2).await?;
    steve.packet::<TextPacket>(since, "they can't sleep by day", |it| it.text_type == TextType::JukeboxPopup).await?;
    live.command("time set midnight").await?;
    // It only gets dark in the next tick
    steve.press(Keys::NONE, 5).await?;
    for round in 1..=2 {
        let since = steve.now();
        steve.click_block(X, GROUND, 2).await?;
        steve
            .until(&format!("they sleep for the time {round}"), |state| state.metadata.has_flag(EntityFlag::Sleeping))
            .await?;
        // Nothing may throw them out again
        steve.press(Keys::NONE, 40).await?;
        ensure!(steve.state().metadata.has_flag(EntityFlag::Sleeping), "they are awake again");
        let timer = live.command("data get entity Steve SleepTimer").await?;
        ensure!(number(&timer)? > 30.0, "the server says {timer}");
        // The server puts them into the bed, which the client did itself
        stayed(&steve, since)?;

        let runtime_entity_id = steve.state().runtime_id;
        steve.send(&PlayerActionPacket::new(runtime_entity_id, PlayerActionType::StopSleep)).await?;
        steve.until("they are awake", |state| !state.metadata.has_flag(EntityFlag::Sleeping)).await?;
        live.server_says("data get entity Steve SleepTimer", ": 0s").await?;
        steve.press(Keys::NONE, 10).await?;
        is_where_the_server_thinks(live, &steve).await?;
        live.teleport(&steve, X, GROUND, 0).await?;
    }
    live.command("time set noon").await?;
    walk(&steve, 180.0, 10).await?;
    is_where_the_server_thinks(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// Copper bars, panes and turtle eggs have another shape on Java.
pub async fn along_blocks(live: &Live) -> Result<()> {
    const X: i32 = 4300;
    let steve = arrive(live, X).await?;
    // The end of a bar that is connected to the north is 0.0625 blocks longer on Java
    let bar: Shape = [0.4375, 0.0, 0.0, 0.5625, 1.0, 0.5];
    let egg: Shape = [0.2, 0.0, 0.2, 0.8, 0.45, 0.8];
    for (i, block, shape) in [
        (0, "minecraft:copper_bars[north=true]", bar),
        (1, "minecraft:glass_pane[north=true]", bar),
        (2, "minecraft:turtle_egg[eggs=1]", egg),
        (3, "minecraft:turtle_egg[eggs=4]", egg),
    ] {
        let x = X + 4 * i;
        live.command(&format!("setblock {x} {GROUND} 4 {block}")).await?;
        steve.state().body.as_mut().context("no body")?.shapes.insert((x, GROUND, 4), vec![shape]);
        // Against each side of it, and then on along it
        for (from, yaw) in [((0, 2), 0.0), ((0, 6), 180.0), ((-2, 4), -90.0), ((2, 4), 90.0)] {
            // They step onto a turtle egg, which breaks once in a hundred times (`TurtleEggBlock.stepOn`)
            live.command(&format!("setblock {x} {GROUND} 4 {block}")).await?;
            live.teleport(&steve, x + from.0, GROUND, from.1).await?;
            steve.until("they see the block", |state| state.block(x, GROUND, 4) != Some("minecraft:air")).await?;
            let since = steve.now();
            for turn in [0.0, 30.0, -30.0] {
                walk(&steve, yaw + turn, 10).await?;
            }
            stayed(&steve, since).with_context(|| format!("at {block} towards {yaw}"))?;
            is_where_the_server_thinks(live, &steve).await.with_context(|| format!("at {block} towards {yaw}"))?;
        }
        // Onto it from above
        live.command(&format!("tp Steve {x}.5 {} 4.4", GROUND + 2)).await?;
        let since = steve.now();
        steve.press(Keys::NONE, 25).await?;
        lands(&steve).await?;
        walk(&steve, 45.0, 15).await?;
        let teleports = teleports(&steve, since);
        ensure!(teleports <= 1, "they were sent back from the top of {block}");
        is_where_the_server_thinks(live, &steve).await?;
        live.command(&format!("setblock {x} {GROUND} 4 minecraft:air")).await?;
    }
    steve.leave().await;
    Ok(())
}

/// Every glider on the chest is an elytra for Bedrock.
pub async fn gliders(live: &Live) -> Result<()> {
    const X: i32 = 4400;
    let steve = arrive(live, X).await?;
    for item in ["minecraft:elytra", "minecraft:diamond_chestplate[minecraft:glider={}]"] {
        live.command(&format!("item replace entity Steve armor.chest with {item}")).await?;
        steve
            .until(&format!("they wear the {item} as an elytra"), |state| state.slot(120, 1).0 == "minecraft:elytra")
            .await?;
        live.command(&format!("tp Steve {X}.5 {} 0.5 0 0", GROUND + 30)).await?;
        steve.until("they are up", |state| state.feet().y > FLOOR + 25.0).await?;
        steve.press(Keys::NONE, 5).await?;
        let since = steve.now();
        steve.look(SOUTH, 10.0);
        steve.state().body.as_mut().context("no body")?.glides = true;
        steve.input(|input| _ = input.input_data.insert(PlayerAuthInputData::StartGliding));
        live.server_says("data get entity Steve FallFlying", ": 1b").await?;
        steve.until("the server lets them glide", |state| state.metadata.has_flag(EntityFlag::Gliding)).await?;
        steve.press(Keys::NONE, 30).await?;
        lands(&steve).await?;
        let far = steve.state().feet().z;
        ensure!(far > 20.0, "they only glided {far} blocks with {item}");
        live.server_says("data get entity Steve FallFlying", ": 0b").await?;
        steve.until("they do not glide anymore", |state| !state.metadata.has_flag(EntityFlag::Gliding)).await?;
        stayed(&steve, since)?;
        is_where_the_server_thinks(live, &steve).await?;
    }
    live.command("item replace entity Steve armor.chest with minecraft:air").await?;
    steve.leave().await;
    Ok(())
}

/// Blocks that change how a player moves. What a fall costs shows if the server knows where they land.
pub async fn special_blocks(live: &Live) -> Result<()> {
    const X: i32 = 4500;
    const HIGH: i32 = 12;
    let steve = arrive(live, X).await?;
    // Which part of the damage of 9 is left
    for (i, block, damage) in [
        (0, "minecraft:stone", 9.0),
        (1, "minecraft:packed_ice", 9.0),
        (2, "minecraft:slime_block", 0.0),
        (3, "minecraft:honey_block", 1.0),
        (4, "minecraft:soul_sand", 9.0),
        (5, "minecraft:hay_block", 1.0),
    ] {
        let x = X + 12 * i;
        live.command(&format!("fill {} {} -3 {} {} 9 {block}", x - 3, GROUND - 1, x + 3, GROUND - 1)).await?;
        // They sink into soul sand and honey, which are lower than a block
        live.teleport_in(&steve, (x as f32 + 0.5, FLOOR, 0.5)).await?;
        // Bedrock calls a slime block only slime
        let below = |state: &ClientState| state.block(x, GROUND - 1, 0).is_some_and(|it| block.starts_with(it));
        steve.until(&format!("they see the {block} below them"), below).await?;
        heal(live, &steve).await?;
        // From somewhere that moves with them, so the fall starts at 0
        live.command(&format!("tp Steve {x}.5 {} 0.5", GROUND + HIGH)).await?;
        steve.until("they are up", |state| state.feet().y > FLOOR + 10.0).await?;
        let since = steve.now();
        steve.press(Keys::NONE, 20).await?;
        if block == "minecraft:slime_block" {
            ensure!(steve.state().body.as_ref().is_some_and(|body| body.velocity.y != -0.0784), "they do not bounce");
            steve.press(Keys::SNEAK, 80).await?;
            steve.press(Keys::NONE, 5).await?;
        }
        lands(&steve).await?;
        let left = 20.0 - damage;
        let health = number(&live.command("data get entity Steve Health").await?)?;
        ensure!((health - left).abs() <= 1.0, "they have {health} instead of {left} after a fall on {block}");
        for keys in [Keys::WALK, Keys { sprint: true, jump: true, ..Keys::WALK }, Keys { sneak: true, ..Keys::WALK }] {
            steve.look(SOUTH, 0.0);
            steve.press(keys, 12).await?;
        }
        steve.press(Keys { jump: false, ..Keys::NONE }, 10).await?;
        lands(&steve).await?;
        stayed(&steve, since).with_context(|| format!("on {block}"))?;
        is_where_the_server_thinks(live, &steve).await.with_context(|| format!("on {block}"))?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn ladder(live: &Live) -> Result<()> {
    const X: i32 = 4600;
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {X} {GROUND} 2 {X} {} 6 minecraft:stone", GROUND + 8)).await?;
    live.command(&format!("fill {X} {GROUND} 1 {X} {} 1 minecraft:ladder[facing=north]", GROUND + 8)).await?;
    {
        let mut state = steve.state();
        let body = state.body.as_mut().context("no body")?;
        for y in GROUND..=GROUND + 8 {
            body.shapes.insert((X, y, 1), vec![[0.0, 0.0, 0.8125, 1.0, 1.0, 1.0]]);
        }
    }
    steve.until("they see the ladder", |state| state.block(X, GROUND + 8, 1) == Some("minecraft:ladder")).await?;
    let since = steve.now();
    walk(&steve, SOUTH, 50).await?;
    let height = steve.state().feet().y - FLOOR;
    ensure!(height > 3.0, "they only climbed {height} blocks");
    is_where_the_server_thinks(live, &steve).await?;
    for _ in 0..20 {
        walk(&steve, SOUTH, 5).await?;
        if steve.state().feet().z > 2.5 {
            break;
        }
    }
    lands(&steve).await?;
    ensure!(
        (steve.state().feet().y - FLOOR - 9.0).abs() < 0.01,
        "they are not on top but at {}",
        steve.state().feet().y
    );
    stayed(&steve, since)?;
    // Down again, holding on to it for a while
    live.teleport_in(&steve, (X as f32 + 0.5, FLOOR + 8.0, 1.4)).await?;
    let since = steve.now();
    steve.press(Keys::NONE, 20).await?;
    steve.press(Keys::SNEAK, 20).await?;
    steve.press(Keys::NONE, 60).await?;
    lands(&steve).await?;
    stayed(&steve, since)?;
    is_where_the_server_thinks(live, &steve).await?;
    has_health(live, 20.0).await?;
    steve.leave().await;
    Ok(())
}

pub async fn water(live: &Live) -> Result<()> {
    const X: i32 = 4700;
    let steve = arrive(live, X).await?;
    // A pool and next to it a column of bubbles
    live.command(&format!("fill {} {GROUND} -3 {} {} 8 minecraft:glass hollow", X - 3, X + 3, GROUND + 7)).await?;
    live.command(&format!("fill {} {GROUND} -2 {} {} 7 minecraft:water", X - 2, X + 2, GROUND + 5)).await?;
    live.command(&format!("fill {} {} -2 {} {} 7 minecraft:air", X - 2, GROUND + 6, X + 2, GROUND + 7)).await?;
    live.command(&format!("setblock {X} {} 5 minecraft:soul_sand", GROUND - 1)).await?;
    live.teleport_in(&steve, (X as f32 + 0.5, FLOOR + 20.0, 0.5)).await?;
    steve.until("they are above the water", |state| state.block(X, GROUND + 5, 0) == Some("minecraft:water")).await?;
    steve.until("the bubbles rise", |state| state.block(X, GROUND + 3, 5) == Some("minecraft:bubble_column")).await?;
    let since = steve.now();
    steve.press(Keys::NONE, 80).await?;
    has_health(live, 20.0).await?;
    ensure!(steve.state().feet().y < FLOOR + 5.0, "they are not in the water");
    is_where_the_server_thinks(live, &steve).await?;
    live.server_says("execute as Steve at @s if block ~ ~ ~ minecraft:water", "Test passed").await?;
    // Swimming makes them small
    steve.input(|input| _ = input.input_data.insert(PlayerAuthInputData::StartSwimming));
    walk(&steve, SOUTH, 15).await?;
    steve.until("they swim", |state| state.metadata.has_flag(EntityFlag::Swimming)).await?;
    steve.input(|input| _ = input.input_data.insert(PlayerAuthInputData::StopSwimming));
    steve.press(Keys { jump: true, ..Keys::WALK }, 20).await?;
    is_where_the_server_thinks(live, &steve).await?;

    live.teleport_in(&steve, (X as f32 + 0.5, FLOOR + 1.0, 5.5)).await?;
    reset_height(&steve);
    steve.press(Keys::NONE, 40).await?;
    let height = highest(&steve) - FLOOR;
    ensure!(height > 5.0, "the bubbles only lift them {height} blocks");
    // They go up and down all the time
    let there = live.position("Steve").await?;
    ensure!(there[1] > f64::from(FLOOR) + 4.0, "they are at {there:?} for the server");
    ensure!(teleports(&steve, since) <= 1, "they were sent back in the water");
    steve.leave().await;
    Ok(())
}

pub async fn powder_snow(live: &Live) -> Result<()> {
    const X: i32 = 4800;
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {} {GROUND} -2 {} {} 6 minecraft:powder_snow", X - 2, X + 2, GROUND + 2)).await?;
    // Who falls more than 2.5 blocks lands on the snow for Java, but not for Bedrock. Geyser does nothing about it.
    live.teleport_in(&steve, (X as f32 + 0.5, FLOOR + 5.0, 0.5)).await?;
    steve.until("they see the snow", |state| state.block(X, GROUND + 2, 0) == Some("minecraft:powder_snow")).await?;
    let since = steve.now();
    steve.press(Keys::NONE, 60).await?;
    has_health(live, 20.0).await?;
    walk(&steve, SOUTH, 20).await?;
    let inside = live.position("Steve").await?;
    ensure!(inside[1] < f64::from(GROUND) + 2.0, "they did not sink in but are at {inside:?} for the server");
    let freezes = number(&live.command("data get entity Steve TicksFrozen").await?)?;
    ensure!(freezes > 10.0, "they only freeze for {freezes} ticks");
    stayed(&steve, since)?;
    is_where_the_server_thinks(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// Below a slab there are 1.5 blocks, which is enough for a sneaking player.
pub async fn sneak_below_slabs(live: &Live) -> Result<()> {
    const X: i32 = 4900;
    let steve = arrive(live, X).await?;
    live.command(&format!(
        "fill {} {} 2 {} {} 6 minecraft:smooth_stone_slab[type=top]",
        X - 1,
        GROUND + 1,
        X + 1,
        GROUND + 1
    ))
    .await?;
    {
        let mut state = steve.state();
        let body = state.body.as_mut().context("no body")?;
        for (x, z) in (X - 1..=X + 1).flat_map(|x| (2..=6).map(move |z| (x, z))) {
            body.shapes.insert((x, GROUND + 1, z), vec![[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]]);
        }
    }
    steve.until("they see the slabs", |state| state.block(X, GROUND + 1, 4) != Some("minecraft:air")).await?;
    let since = steve.now();
    walk(&steve, SOUTH, 20).await?;
    let z = steve.state().feet().z;
    ensure!((z - 1.7).abs() < 0.01, "the slabs do not stop them, they are at {z}");
    is_where_the_server_thinks(live, &steve).await?;

    let sneak = Keys { sneak: true, ..Keys::WALK };
    // They are only small for the server after its next tick
    steve.press(Keys::SNEAK, 5).await?;
    steve.press(sneak, 40).await?;
    let z = steve.state().feet().z;
    ensure!((3.0..6.0).contains(&z), "they are not below the slabs but at {z}");
    is_where_the_server_thinks(live, &steve).await?;
    live.server_says("execute as Steve if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{flags:{is_sneaking:true}}}", "Test passed").await?;
    steve.press(sneak, 70).await?;
    steve.press(Keys::NONE, 1).await?;
    // The keys end the sneaking
    steve.state().body.as_mut().context("no body")?.keys = Keys::NONE;
    walk(&steve, SOUTH, 10).await?;
    let z = steve.state().feet().z;
    ensure!(z > 7.3, "they did not come out but are at {z}");
    stayed(&steve, since)?;
    is_where_the_server_thinks(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn emotes(live: &Live) -> Result<()> {
    const WAVE: &str = "4c8ae710-df2e-47cd-814d-cc7bf21a3d67";
    let steve = arrive(live, 5000).await?;
    let alex = live.join_at("Alex", 5002, 0).await?;
    let far = live.join_at("Kai", 5800, 0).await?;
    alex.until("they see Steve", |state| state.player("Steve").is_some()).await?;
    let steve_for_alex = {
        let state = alex.state();
        let id = state.entities.iter().find(|(_, it)| it.player.as_ref().is_some_and(|(_, name)| name == "Steve"));
        *id.context("Steve is gone")?.0
    };
    let since = alex.now();
    let own_id = steve.state().runtime_id;
    for id in ["not-an-emote", WAVE, WAVE, WAVE] {
        steve.send(&EmotePacket::new(own_id, id)).await?;
    }
    let emote = alex.packet::<EmotePacket>(since, "Steve waves", |_| true).await?;
    ensure!((emote.runtime_entity_id, &*emote.emote_id) == (steve_for_alex, WAVE), "they see {emote:?}");
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    steve.send(&EmotePacket::new(own_id, WAVE)).await?;
    steve.press(Keys::NONE, 10).await?;
    let seen = alex.packets::<EmotePacket>(since).len();
    ensure!(seen == 2, "Alex sees {seen} emotes instead of 2");
    for other in [&steve, &far] {
        ensure!(other.packets::<EmotePacket>(Moment::START).is_empty(), "{} sees an emote", other.name());
    }
    steve.leave().await;
    alex.leave().await;
    far.leave().await;
    Ok(())
}

/// The server turns them, and what they send afterwards fits to it.
pub async fn turned_by_the_server(live: &Live) -> Result<()> {
    const X: i32 = 5100;
    let steve = arrive(live, X).await?;
    live.command(&format!("summon minecraft:cow {X}.5 {GROUND} -9.5 {{Tags:[\"live\"],NoAI:1b}}")).await?;
    let up = (100.0 - 1.62_f32).atan2(10.0).to_degrees();
    for (command, yaw, pitch) in [
        ("rotate Steve 90 20".to_owned(), 90.0, 20.0),
        (format!("rotate Steve facing {}.5 {} 0.5", X + 10, GROUND + 100), -90.0, -up),
        ("rotate Steve facing entity @e[type=cow,tag=live,limit=1] feet".to_owned(), 180.0, 0.0),
        ("execute as Steve at @s run tp @s ~ ~ ~ 45 -30".to_owned(), 45.0, -30.0),
        (
            "execute as Steve at @s run tp @s ~ ~ ~ facing entity @e[type=cow,tag=live,limit=1] feet".to_owned(),
            180.0,
            0.0,
        ),
    ] {
        steve.look(10.0, 0.0);
        looks_for_the_server(live, &steve, 10.0, 0.0).await?;
        live.command(&command).await?;
        steve
            .until(&format!("\"{command}\" turns them to {yaw} {pitch}"), |state| {
                let looks_up = state.body.as_ref().map_or(0.0, |body| body.pitch);
                angle(state.yaw - yaw) < 1.0 && (looks_up - pitch).abs() < 1.0
            })
            .await?;
        steve.press(Keys::NONE, 10).await?;
        looks_for_the_server(live, &steve, yaw, pitch).await.with_context(|| format!("after \"{command}\""))?;
        is_where_the_server_thinks(live, &steve).await?;
    }
    steve.leave().await;
    Ok(())
}

/// Waits until the server knows where Steve looks.
///
/// Paper ignores one movement after a teleport if a command turned the player, and Geyser only tells
/// it a direction once. So Steve turns a little if it does not know, as every player does all the time.
async fn looks_for_the_server(live: &Live, steve: &Client, yaw: f32, pitch: f32) -> Result<()> {
    let mut seen = Vec::new();
    for turn in [0.0, 0.5].into_iter().cycle().take(20) {
        let at = rotation(live).await?;
        if angle(at[0] - yaw) < 1.0 && (at[1] - pitch).abs() < 1.0 {
            return Ok(());
        }
        seen.push(at);
        if seen.len() > 3 {
            steve.look(yaw + turn, pitch);
        }
        steve.press(Keys::NONE, 2).await?;
    }
    bail!("the server has {seen:?} instead of {yaw} {pitch}")
}

/// Where Steve looks for the server
async fn rotation(live: &Live) -> Result<[f32; 2]> {
    let answer = live.command("data get entity Steve Rotation").await?;
    let numbers = answer.split(['[', ']', ',']).filter_map(|it| it.trim().trim_end_matches('f').parse().ok());
    <[f32; 2]>::try_from(numbers.collect::<Vec<_>>()).ok().with_context(|| format!("the server says {answer}"))
}

/// How far two directions are apart
fn angle(difference: f32) -> f32 {
    ((difference + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// Pistons take players along, up and to the side, and slime blocks throw them.
pub async fn pistons(live: &Live) -> Result<()> {
    const X: i32 = 5200;
    let steve = arrive(live, X).await?;
    live.paper.run(&format!("fill {X} {GROUND} 0 {} {} 5 minecraft:air", X + 21, GROUND + 4)).await?;

    live.command(&format!("setblock {X} {GROUND} 0 minecraft:piston[facing=up]")).await?;
    live.teleport(&steve, X, GROUND + 1, 0).await?;
    lands(&steve).await?;
    live.command(&format!("setblock {} {GROUND} 0 minecraft:redstone_block", X + 1)).await?;
    steve.until("the piston lifts them", |state| state.feet().y > FLOOR + 1.9).await?;
    steve.press(Keys::NONE, 20).await?;
    is_where_the_server_thinks(live, &steve).await.context("on the piston")?;
    let height = steve.state().feet().y - FLOOR;
    ensure!((height - 2.0).abs() < 0.1, "they stand {height} blocks high on the piston");

    let x = X + 10;
    live.command(&format!("setblock {x} {GROUND} 0 minecraft:piston[facing=south]")).await?;
    live.teleport(&steve, x, GROUND, 1).await?;
    let since = steve.now();
    live.command(&format!("setblock {} {GROUND} 0 minecraft:redstone_block", x + 1)).await?;
    steve.until("the piston pushes them away", |state| state.feet().z > 1.9).await?;
    steve.press(Keys::NONE, 20).await?;
    let z = steve.state().feet().z;
    // 2.3 is next to the piston. An input that was on its way takes some of a push back, with Java Geyser too.
    ensure!((1.9..2.5).contains(&z), "the piston pushed them to {z} with {:?}", own_teleports(&steve, since));
    is_where_the_server_thinks(live, &steve).await.context("next to the piston")?;

    let x = X + 20;
    live.command(&format!("setblock {x} {GROUND} 0 minecraft:piston[facing=up]")).await?;
    live.command(&format!("setblock {x} {} 0 minecraft:slime_block", GROUND + 1)).await?;
    live.teleport(&steve, x, GROUND + 2, 0).await?;
    lands(&steve).await?;
    let since = steve.now();
    live.command(&format!("setblock {} {GROUND} 0 minecraft:redstone_block", x + 1)).await?;
    // How high they fly is up to the client: the proxy also puts them back once, as Java Geyser does, and
    // only a real client knows what is left of its speed then.
    let own_id = steve.state().runtime_id;
    let up = Vector3f::new(0.0, 1.0, 0.0);
    steve
        .packet::<SetEntityMotionPacket>(since, "the slime block throws them", |it| {
            it.runtime_entity_id == own_id && it.motion == up
        })
        .await?;
    steve.press(Keys::SNEAK, 60).await?;
    lands(&steve).await?;
    let since = steve.now();
    steve.press(Keys::NONE, 20).await?;
    stayed(&steve, since).context("on the slime block")?;
    is_where_the_server_thinks(live, &steve).await.context("on the slime block")?;
    steve.leave().await;
    Ok(())
}

/// A trident with riptide pulls them along in the rain, and hurts what is in their way.
pub async fn riptide(live: &Live) -> Result<()> {
    const X: i32 = 5300;
    let steve = arrive(live, X).await?;
    live.command("item replace entity Steve weapon.mainhand with minecraft:trident[enchantments={riptide:3}]").await?;
    steve.until("they hold the trident", |state| state.slot(0, 0).0 == "minecraft:trident").await?;
    live.command(&format!("summon minecraft:husk {X}.5 {GROUND} 8.5 {{Tags:[\"live\"],NoAI:1b}}")).await?;
    live.command("weather rain").await?;
    let result = flies_with_riptide(live, &steve).await;
    live.command("weather clear").await?;
    result?;
    steve.leave().await;
    Ok(())
}

async fn flies_with_riptide(live: &Live, steve: &Client) -> Result<()> {
    steve.press(Keys::NONE, 20).await?;
    steve.look(SOUTH, 0.0);
    steve.press(Keys::NONE, 3).await?;
    let since = steve.now();
    steve.use_item().await?;
    steve.press(Keys::NONE, 15).await?;
    steve.release_item().await?;
    {
        let mut state = steve.state();
        // The client throws the player on its own, as in Java. On the ground it lifts them first.
        state.position.y += 1.2;
        state.body.as_mut().context("no body")?.velocity = Vector3f::new(0.0, 0.0, 3.0);
    }
    steve.input(|input| _ = input.input_data.insert(PlayerAuthInputData::StartSpinAttack));
    steve.press(Keys::NONE, 20).await?;
    steve.input(|input| _ = input.input_data.insert(PlayerAuthInputData::StopSpinAttack));
    lands(steve).await?;
    let far = steve.state().feet().z;
    ensure!(far > 10.0, "they only flew {far} blocks");
    stayed(steve, since)?;
    is_where_the_server_thinks(live, steve).await?;
    let health = number(&live.command("data get entity @e[type=husk,tag=live,limit=1] Health").await?)?;
    ensure!(health < 20.0, "the husk in their way was not hurt");
    Ok(())
}

/// Steve with a body on an empty place
pub async fn arrive(live: &Live, x: i32) -> Result<Client> {
    let steve = live.join_at("Steve", x, 0).await?;
    steve.wake_up();
    steve.press(Keys::NONE, 10).await?;
    // What other scenarios left behind, like the chicken of an egg. Whatever dies is still there for a second.
    live.server_says("kill @e[type=!player]", "No entity was found").await?;
    steve.until("nothing else is there", |state| state.entities.values().all(|it| it.player.is_some())).await?;
    heal(live, &steve).await?;
    Ok(steve)
}

pub async fn walk(client: &Client, yaw: f32, ticks: u32) -> Result<()> {
    client.look(yaw, 0.0);
    client.press(Keys::WALK, ticks).await
}

pub async fn lands(client: &Client) -> Result<()> {
    client.press(Keys::NONE, 3).await?;
    client
        .until(&format!("{} stands on something", client.name()), |state| {
            state.body.as_ref().is_some_and(|it| it.on_ground)
        })
        .await
}

/// How often the server or the proxy put somebody somewhere else
pub fn teleports(client: &Client, since: Moment) -> usize {
    own_teleports(client, since).len()
}

fn own_teleports(client: &Client, since: Moment) -> Vec<Vector3f> {
    let own_id = client.state().runtime_id;
    let moves = client.packets::<MovePlayerPacket>(since);
    moves.iter().filter(|it| it.runtime_entity_id == own_id).map(|it| it.position).collect()
}

pub fn stayed(client: &Client, since: Moment) -> Result<()> {
    let sent_back = own_teleports(client, since);
    ensure!(sent_back.is_empty(), "{} was sent back to {sent_back:?}", client.name());
    Ok(())
}

pub async fn is_where_the_server_thinks(live: &Live, client: &Client) -> Result<()> {
    // The last movement has to arrive
    client.press(Keys::NONE, 4).await?;
    let mut there = [0.0; 3];
    // A busy server is a few ticks late
    for _ in 0..20 {
        there = live.position(client.name()).await?;
        let here = client.state().feet();
        let distance = [there[0] - f64::from(here.x), there[1] - f64::from(here.y), there[2] - f64::from(here.z)];
        // What the shapes of the blocks differ
        if distance.iter().all(|it| it.abs() < 0.15) {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let here = client.state().feet();
    bail!("{} is at {} {} {}, but at {there:?} for the server", client.name(), here.x, here.y, here.z)
}

pub fn number(answer: &str) -> Result<f64> {
    let value = answer.rsplit(": ").next().unwrap_or_default().trim_end_matches(|it: char| it.is_ascii_alphabetic());
    value.parse().with_context(|| format!("the server says {answer}"))
}

async fn has_health(live: &Live, expected: f64) -> Result<()> {
    let health = number(&live.command("data get entity Steve Health").await?)?;
    ensure!(health == expected, "they have {health} health instead of {expected}");
    Ok(())
}

pub async fn heal(live: &Live, client: &Client) -> Result<()> {
    live.command("effect give Steve minecraft:instant_health 1 10 true").await?;
    client.until("they are healthy", |state| state.attributes.get("minecraft:health") == Some(&20.0)).await
}

fn reset_height(client: &Client) {
    if let Some(body) = &mut client.state().body {
        body.highest = f32::MIN;
    }
}

fn highest(client: &Client) -> f32 {
    client.state().body.as_ref().map_or(f32::MIN, |body| body.highest)
}
