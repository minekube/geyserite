//! What only few players come across, but where they are stuck if it does not work

use std::collections::VecDeque;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue, Vector3f};
use geyserite_test_harness::client::{Client, ClientState, EntityClick, Moment, SeenEntity, INVENTORY};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};

const OVERWORLD: i32 = 0;
const END: i32 = 2;

/// Somebody goes home from the End. The first time the server waits until they saw the credits.
///
/// Paper 26.4.1 always says that they know the credits already, also the first time. Geyser believes
/// that and goes on at once, so nobody sees them on Bedrock.
pub async fn end_portal(live: &Live) -> Result<()> {
    const X: i32 = 3000;
    let end = "execute in minecraft:the_end run";
    live.command(&format!("{end} forceload add {X} 0 {} 8", X + 8)).await?;
    live.server_says(&format!("execute in minecraft:the_end if loaded {X} 99 0"), "Test passed").await?;
    live.command(&format!("{end} fill {X} 99 0 {} 99 8 minecraft:quartz_block", X + 8)).await?;
    live.command(&format!("{end} fill {X} 100 0 {} 103 8 minecraft:air", X + 8)).await?;
    live.command(&format!("{end} setblock {} 100 4 minecraft:end_portal", X + 4)).await?;
    // The server remembers who saw them already, and no command makes it forget that
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let name = format!("Hero{started}");
    let hero = live.join_at(&name, X, 0).await?;
    live.command(&format!("spawnpoint {name} {} {GROUND} 0", X + 20)).await?;

    for what in ["for the first time", "once more"] {
        live.command(&format!("{end} tp {name} {X}.5 100 0.5")).await?;
        hero.until(&format!("they are in the End {what}"), |state| state.dimension == END && !state.changes_dimension)
            .await?;
        let since = hero.now();
        live.command(&format!("{end} tp {name} {}.5 100 4.5", X + 4)).await?;
        let home = X as f32 + 20.5;
        hero.until(&format!("they are at home {what}"), |state| {
            state.dimension == OVERWORLD && !state.changes_dimension && (state.feet().x - home).abs() < 2.0
        })
        .await?;
        let credits = hero.packets::<ShowCreditsPacket>(since).len();
        ensure!(credits == 0, "the credits start when they go home {what}, as they do not with the original");
        let to = hero.state().feet().x + 2.0;
        hero.walk_to(to, 0.5).await?;
        live.server_says(&format!("data get entity {name} Pos"), &format!("[{to:.1}")).await?;
    }
    live.command(&format!("{end} setblock {} 100 4 minecraft:air", X + 4)).await?;
    live.command(&format!("{end} forceload remove {X} 0 {} 8", X + 8)).await?;
    hero.leave().await;
    Ok(())
}

pub async fn fishing(live: &Live) -> Result<()> {
    const X: i32 = 3100;
    const HOOK: &str = "minecraft:fishing_hook";
    let steve = live.join_at("Steve", X, 0).await?;
    // To the south, the server remembers where they looked the last time
    live.command(&format!("tp Steve {X}.5 {GROUND} 0.5 0 0")).await?;
    steve.until("they look at the south", |state| state.yaw.abs() < 1.0).await?;
    live.command("item replace entity Steve hotbar.0 with minecraft:fishing_rod[enchantments={lure:5}]").await?;
    steve.until("they have a rod", |state| state.slot(INVENTORY, 0).0 == "minecraft:fishing_rod").await?;
    steve.hold(0).await?;

    // Without speed it does not walk, but it can be pulled
    let data = "Tags:[\"live\"],Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0d}]";
    live.command(&format!("summon minecraft:villager {X}.5 {GROUND} 5.5 {{{data}}}")).await?;
    steve.until("they see the villager", |state| state.entities_of("minecraft:villager_v2").next().is_some()).await?;
    let villager =
        steve.state().entities_of("minecraft:villager_v2").next().map(|it| it.unique_id).context("it is gone")?;
    let distance = |state: &ClientState| {
        state.entities_of("minecraft:villager_v2").next().map_or(f32::MAX, |it| it.position.z - state.feet().z)
    };
    steve.use_item().await?;
    steve
        .until("the hook is in the villager", |state| {
            state.entities_of(HOOK).any(|hook| {
                let id = |id| match hook.metadata.entries.get(&id) {
                    Some(EntityDataValue::Long(id)) => *id,
                    _ => 0,
                };
                id(entity_data_id::OWNER_EID) == state.unique_id && id(entity_data_id::TARGET_EID) == villager
            })
        })
        .await?;
    let before = distance(&steve.state());
    steve.use_item().await?;
    steve.until("the villager comes closer", |state| distance(state) < before - 0.3).await?;
    steve.until("the hook is gone", |state| state.entities_of(HOOK).next().is_none()).await?;
    live.command("kill @e[tag=live]").await?;

    live.command(&format!("fill {} {} 2 {} {} 15 minecraft:water", X - 3, GROUND - 2, X + 3, GROUND - 1)).await?;
    let deadline = Instant::now() + Duration::from_secs(60);
    // A fish can be gone before the hook is pulled out
    while steve.state().slot(INVENTORY, 1).0 == "minecraft:air" {
        ensure!(Instant::now() < deadline, "they do not get a fish");
        steve.use_item().await?;
        steve
            .until("the hook swims", |state| {
                state
                    .entities_of(HOOK)
                    .any(|hook| (hook.position.y - GROUND as f32).abs() < 0.5 && hook.position.z > 2.0)
            })
            .await?;
        // The hook makes the same sound when it falls into the water
        sleep(Duration::from_secs(1)).await;
        let since = steve.now();
        steve.until_within(Duration::from_secs(20), "a fish bites", |state| has_splash(state, since)).await?;
        steve.use_item().await?;
        steve.until("the hook is out of the water", |state| state.entities_of(HOOK).next().is_none()).await?;
        sleep(Duration::from_secs(1)).await;
    }
    live.command(&format!("fill {} {} 2 {} {} 15 minecraft:dirt", X - 3, GROUND - 2, X + 3, GROUND - 2)).await?;
    live.command(&format!("fill {} {} 2 {} {} 15 minecraft:grass_block", X - 3, GROUND - 1, X + 3, GROUND - 1)).await?;
    steve.leave().await;
    Ok(())
}

/// A hook that goes up and down in the water makes the same sound, but almost silent.
fn has_splash(state: &ClientState, since: Moment) -> bool {
    since.packets(state).iter().any(|(_, packet)| {
        let sound = packet.as_any().downcast_ref::<PlaySoundPacket>();
        sound.is_some_and(|it| it.sound == "random.splash" && it.volume > 0.1)
    })
}

/// It flies around, only its head takes the whole damage, and it dies at the portal.
pub async fn dragon(live: &Live) -> Result<()> {
    const DRAGON: &str = "minecraft:ender_dragon";
    const SELECTOR: &str = "@e[type=minecraft:ender_dragon,limit=1]";
    const HOVERS: &str = "0.5 130 30.5";
    // Nothing a dragon could break
    const PLATFORM: &str = "minecraft:bedrock";
    let end = "execute in minecraft:the_end run";
    let steve = live.join_at("Steve", 3200, 0).await?;
    live.command("effect give Steve minecraft:resistance infinite 255 true").await?;
    for (attribute, value) in [("attack_damage", 20), ("attack_speed", 100), ("knockback_resistance", 1)] {
        live.command(&format!("attribute Steve minecraft:{attribute} base set {value}")).await?;
    }
    live.command(&format!("{end} forceload add -64 -64 63 63")).await?;
    live.server_says("execute in minecraft:the_end if loaded 0 99 0", "Test passed").await?;
    live.command(&format!("{end} setblock 0 129 0 {PLATFORM}")).await?;
    live.command(&format!("{end} tp Steve 0.5 130 0.5")).await?;
    steve.until("they are in the End", |state| state.dimension == END && !state.changes_dimension).await?;
    // They heal it
    let _ = live.command(&format!("{end} execute as @e[type=minecraft:end_crystal] run kill @s")).await;
    // The server has one of its own the first time
    live.command(&format!(
        "{end} execute unless entity {SELECTOR} run summon minecraft:ender_dragon 0 110 0 {{DragonPhase:0}}"
    ))
    .await?;
    steve.until("they see the dragon", |state| state.entities_of(DRAGON).next().is_some()).await?;

    let since = steve.now();
    let started = Instant::now();
    // Where it was in the last second, as the client is behind the server
    let mut trail = VecDeque::<Vector3f>::new();
    let (mut way, mut seen) = (0.0, 0);
    while started.elapsed() < Duration::from_secs(20) {
        let answer = live.command(&format!("data get entity {SELECTOR} Pos")).await?;
        let there = read_position(&answer)?;
        way += trail.back().map_or(0.0, |last| far(*last, there));
        trail.push_back(there);
        if trail.len() > 5 {
            trail.pop_front();
        }
        // It also flies further away than players see
        let shown = steve.state().entities_of(DRAGON).next().map(|it| it.position);
        if let Some(here) = shown {
            let off = trail.iter().map(|there| far(here, *there)).fold(f32::MAX, f32::min);
            ensure!(off < 10.0, "the dragon is at {there:?}, but they see it at {here:?}");
            seen += 1;
        }
        sleep(Duration::from_millis(200)).await;
    }
    ensure!(way > 50.0, "the dragon only flew {way} blocks");
    ensure!(seen > 20, "they only saw the dragon {seen} times");
    let flaps = steve.packets::<PlaySoundPacket>(since).iter().filter(|it| it.sound == "mob.enderdragon.flap").count();
    ensure!(flaps > 3, "its wings are heard {flaps} times in 20 s");

    // Now it stays near Steve
    live.command(&format!("{end} tp {SELECTOR} {HOVERS}")).await?;
    live.command(&format!("data merge entity {SELECTOR} {{DragonPhase:10,Health:200f}}")).await?;
    steve
        .until("the dragon is in front of them", |state| {
            state.entities_of(DRAGON).any(|it| far(it.position, Vector3f::new(0.5, 130.0, 30.5)) < 5.0)
        })
        .await?;
    let mut health = 200.0;
    // The head has a width of 1, and only the wings one of 4
    for (part, width, damage) in [("head", 1.0, 20.0), ("wing", 4.0, 6.0)] {
        sleep(Duration::from_secs(1)).await;
        let (id, at) = {
            let state = steve.state();
            let is_part = |it: &SeenEntity| {
                it.identifier == "minecraft:armor_stand"
                    && it.metadata.entries.get(&entity_data_id::WIDTH) == Some(&EntityDataValue::Float(width))
            };
            state
                .entities
                .iter()
                .find(|(_, it)| is_part(it))
                .map(|(id, it)| (*id, it.position))
                .with_context(|| format!("the dragon has no {part}"))?
        };
        let (x, y, z) = (at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32);
        live.command(&format!("{end} setblock {x} {} {z} {PLATFORM}", y - 1)).await?;
        live.command(&format!("{end} tp Steve {}.0 {y} {}.0", at.x.floor(), at.z.floor())).await?;
        steve.until(&format!("they are at the {part}"), |state| (state.feet().y - y as f32).abs() < 0.1).await?;
        sleep(Duration::from_millis(300)).await;
        steve.click_entity(id, EntityClick::Attack).await?;
        health -= damage;
        let is_hit = live.server_says(&format!("data get entity {SELECTOR} Health"), &format!("{health:.1}f")).await;
        live.command(&format!("{end} setblock {x} {} {z} minecraft:air", y - 1)).await?;
        is_hit.with_context(|| format!("the {part} takes the wrong damage"))?;
    }

    live.command(&format!("{end} tp Steve 0.5 130 0.5")).await?;
    let since = steve.now();
    // It dies on the spot while it hovers. At the portal it would die in the moment in which it starts to,
    // and then not even the original Geyser tells the client.
    live.command(&format!("{end} tp {SELECTOR} {HOVERS}")).await?;
    live.command(&format!("data merge entity {SELECTOR} {{DragonPhase:0}}")).await?;
    live.command(&format!("damage {SELECTOR} 1000 minecraft:player_attack by Steve")).await?;
    steve
        .until_within(Duration::from_secs(90), "the dragon dies", |state| {
            since.packets(state).iter().any(|(_, packet)| {
                let event = packet.as_any().downcast_ref::<EntityEventPacket>();
                event.is_some_and(|it| it.event_type == EntityEventType::EnderDragonDeath)
            })
        })
        .await?;
    steve
        .until_within(Duration::from_secs(40), "nothing is left of the dragon", |state| {
            state.entities_of(DRAGON).next().is_none() && state.entities_of("minecraft:armor_stand").next().is_none()
        })
        .await?;
    live.command(&format!("{end} setblock 0 129 0 minecraft:air")).await?;
    live.command(&format!("{end} forceload remove -64 -64 63 63")).await?;
    live.command(&format!("execute in minecraft:overworld run tp Steve 3200.5 {GROUND} 0.5")).await?;
    steve.until("they are back", |state| state.dimension == OVERWORLD && !state.changes_dimension).await?;
    steve.leave().await;
    Ok(())
}

/// "Ender Dragon has the following entity data: [1.5d, 70.0d, -3.25d]"
fn read_position(answer: &str) -> Result<Vector3f> {
    let list = answer.split_once(": [").and_then(|(_, it)| it.split_once(']')).context("this is no position")?.0;
    let numbers: Vec<f32> = list.split(", ").map(|it| it.trim_end_matches('d').parse()).collect::<Result<_, _>>()?;
    let [x, y, z] = numbers[..] else { anyhow::bail!("{list} is no position") };
    Ok(Vector3f::new(x, y, z))
}

fn far(a: Vector3f, b: Vector3f) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

pub async fn spectator(live: &Live) -> Result<()> {
    const X: i32 = 3300;
    /// Of the eyes of a cow
    const EYES: f32 = 1.4 * 0.85;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("gamemode spectator Steve").await?;
    for (how, id) in [("sneaking", "first"), ("its death", "second")] {
        let data = format!("Tags:[\"live\",\"{id}\"],NoAI:1b,Silent:1b,Rotation:[90f,20f]");
        live.command(&format!("summon minecraft:cow {X}.5 {GROUND} 4.5 {{{data}}}")).await?;
        steve.until("they see a cow", |state| state.entities_of("minecraft:cow").next().is_some()).await?;
        let since = steve.now();
        live.command(&format!("spectate @e[tag={id},limit=1] Steve")).await?;
        sees_from(&steve, since, X as f32 + 0.5, GROUND as f32 + EYES).await?;
        // The camera goes with the cow
        let since = steve.now();
        live.command(&format!("tp @e[tag={id}] {}.5 {} 4.5", X + 3, GROUND + 2)).await?;
        sees_from(&steve, since, X as f32 + 3.5, GROUND as f32 + 2.0 + EYES).await?;

        let since = steve.now();
        if how == "sneaking" {
            use PlayerAuthInputData::{SneakCurrentRaw, SneakDown, Sneaking, StartSneaking, StopSneaking};
            steve.input(|input| input.input_data.extend([SneakCurrentRaw, SneakDown, Sneaking, StartSneaking]));
            for _ in 0..5 {
                steve.input(|input| input.input_data.extend([SneakCurrentRaw, SneakDown, Sneaking]));
            }
            steve.input(|input| input.input_data.extend([StopSneaking]));
        } else {
            live.command(&format!("kill @e[tag={id}]")).await?;
        }
        steve
            .packet(since, &format!("{how} gives their own camera back"), |it: &CameraInstructionPacket| {
                it.clear == Some(true)
            })
            .await?;
        let since = steve.now();
        sleep(Duration::from_millis(500)).await;
        let views = steve.packets::<CameraInstructionPacket>(since);
        ensure!(views.is_empty(), "the camera still changes after {how}: {views:?}");
        let _ = live.command("kill @e[type=minecraft:cow]").await;
        steve.until("no cow is left", |state| state.entities_of("minecraft:cow").next().is_none()).await?;
    }
    live.command("gamemode survival Steve").await?;
    // They are where the last cow was, and can walk again
    live.teleport(&steve, X, GROUND, 0).await?;
    steve.walk_to(X as f32 + 2.5, 0.5).await?;
    live.server_says("data get entity Steve Pos", &format!("[{}.5", X + 2)).await?;
    steve.leave().await;
    Ok(())
}

async fn sees_from(client: &Client, since: Moment, x: f32, y: f32) -> Result<()> {
    client
        .packet(since, &format!("they see from {x} {y}"), |it: &CameraInstructionPacket| {
            let set = it.set_instruction.as_ref();
            let is_there =
                |at: &Vector3f| (at.x - x).abs() < 0.05 && (at.y - y).abs() < 0.05 && (at.z - 4.5).abs() < 0.05;
            // Down and to the west, as the cow
            let is_turned =
                set.and_then(|it| it.rot).is_some_and(|it| (it.x - 20.0).abs() < 2.0 && (it.y - 90.0).abs() < 2.0);
            is_turned && set.and_then(|it| it.pos.as_ref()).is_some_and(is_there)
        })
        .await
        .map(|_| ())
}

/// Plugins use them for buttons that nobody sees.
pub async fn interaction(live: &Live) -> Result<()> {
    const X: i32 = 3400;
    let steve = live.join_at("Steve", X, 0).await?;
    let alex = live.join_at("Alex", X + 2, 0).await?;
    let steve_id = steve.state().unique_id;
    alex.until("they see Steve", |state| state.player("Steve").is_some()).await?;
    let is_steve = |it: &SeenEntity| it.player.as_ref().is_some_and(|(_, name)| name == "Steve");
    let steve_for_alex =
        *alex.state().entities.iter().find(|(_, it)| is_steve(it)).context("Alex does not see Steve")?.0;
    for swings in [true, false] {
        let data = format!("Tags:[\"live\"],width:1f,height:2f,response:{}b", u8::from(swings));
        live.command(&format!("summon minecraft:interaction {X}.5 {GROUND} 2.5 {{{data}}}")).await?;
        // As with the original it comes with a size of 1 x 1. The server says in its next packet how large it is and
        // whether it responds.
        let size = [(entity_data_id::WIDTH, 1.0), (entity_data_id::HEIGHT, 2.0)];
        let is_there = |it: &SeenEntity| {
            it.player.is_none()
                && size.iter().all(|(id, it_has)| it.metadata.entries.get(id) == Some(&EntityDataValue::Float(*it_has)))
        };
        steve.until("they get the interaction with its size", |state| state.entities.values().any(is_there)).await?;
        let id = *steve.state().entities.iter().find(|(_, it)| is_there(it)).context("it is gone")?.0;
        let since = steve.now();
        steve.click_entity(id, EntityClick::Interact).await?;
        clicked_by_steve(live, "target").await?;
        let own = steve.state().runtime_id;
        let is_own = |it: &AnimatePacket| it.runtime_entity_id == own;
        if swings {
            steve.packet(since, "their own arm swings", is_own).await?;
        } else {
            sleep(Duration::from_millis(500)).await;
            let swung = steve.packets(since).iter().any(is_own);
            ensure!(!swung, "the arm of Steve swings, but the interaction does not respond");
        }

        let since = alex.now();
        steve.click_entity(id, EntityClick::Attack).await?;
        clicked_by_steve(live, "attacker").await?;
        alex.packet(since, "the arm of Steve swings", |it: &AnimatePacket| it.runtime_entity_id == steve_for_alex)
            .await?;
        live.command("kill @e[tag=live]").await?;
        steve.until("it is gone", |state| state.entities.values().all(|it| it.player.is_some())).await?;
    }
    ensure!(steve.state().unique_id == steve_id, "Steve is somebody else now");
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

async fn clicked_by_steve(live: &Live, relation: &str) -> Result<()> {
    let command = format!("execute as @e[tag=live] on {relation} if entity @s[name=Steve]");
    live.server_says(&command, "Test passed").await
}
