//! An overworld of 2,032 blocks, with `extras.show-tall-worlds`. `--tall` runs these.
//!
//! The client is somewhere else than the server has it, by an offset that nobody tells it. So everything here is at its
//! place on the server, and [`Player::seen`] is where the client has to have it.

use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{ContainerType, PlayerAuthInputData as Input, UpdateBlockPacket};
use geyserite_test_harness::client::{
    chest as slot_of_chest, own, Client, ClientState, EntityClick, Keys, Moment, INVENTORY,
};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};
use crate::movement::lands;

type Block = (i32, i32, i32);

/// The end of the world
const END: i32 = 1968;
/// The height of the feet on the floor near it
const TOP: i32 = 1900;
/// As much as the client can show
const SHOWN: i32 = 576;

/// Somebody who plays in the tall world
struct Player<'a> {
    live: &'a Live,
    client: Client,
}

impl<'a> Player<'a> {
    async fn join(live: &'a Live, name: &str, at: Block) -> Result<Self> {
        let player = Self { live, client: live.join_at(name, 0, 0).await? };
        player.go_to(at).await?;
        Ok(player)
    }

    /// How far everything is from where the client has it. Only whole sections, and only once the client is there.
    async fn offset(&self) -> Result<Block> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let real = self.live.position(self.client.name()).await?;
            let at = self.client.state().feet();
            let distance = [real[0] - f64::from(at.x), real[1] - f64::from(at.y), real[2] - f64::from(at.z)];
            let [x, y, z] = distance.map(|it| (it / 16.0).round() as i32 * 16);
            if [x, y, z].iter().zip(distance).all(|(offset, it)| (it - f64::from(*offset)).abs() < 0.1) {
                return Ok((x, y, z));
            }
            ensure!(Instant::now() < deadline, "they are at {at:?} and at {real:?} for the server");
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Where the client has this block of the server
    async fn seen(&self, (x, y, z): Block) -> Result<Block> {
        let offset = self.offset().await?;
        Ok((x - offset.0, y - offset.1, z - offset.2))
    }

    async fn go_to(&self, at: Block) -> Result<()> {
        self.live.teleport_in(&self.client, (at.0 as f32 + 0.5, at.1 as f32, at.2 as f32 + 0.5)).await?;
        self.is_at(at).await
    }

    /// Waits until they are there, with something to stand on.
    async fn is_at(&self, (x, y, z): Block) -> Result<()> {
        // The server puts whoever respawns a bit above the floor
        let name = self.client.name();
        let on_floor = format!("execute as {name} at @s if entity @s[x={x}.5,y={y},z={z}.5,distance=..0.5]");
        self.live.server_says(&on_floor, "Test passed").await?;
        let below = self.seen((x, y - 1, z)).await?;
        let sees_floor = |state: &ClientState| state.block(below.0, below.1, below.2).is_some_and(|it| it != AIR);
        self.client.until(&format!("they see what is below them at {x} {y} {z}"), sees_floor).await?;
        let feet = self.client.state().feet();
        let has_world = self.client.state().height_of(0).has(feet.y.floor() as i32);
        ensure!(self.client.state().dimension != 0 || has_world, "at {feet:?} the client has no world");
        Ok(())
    }

    async fn sees(&self, at: Block, block: &str) -> Result<()> {
        let (x, y, z) = self.seen(at).await?;
        let what = format!("{} sees {block} at {at:?}", self.client.name());
        self.client.until(&what, |state| state.block(x, y, z) == Some(block)).await
    }

    async fn click(&self, at: Block) -> Result<()> {
        let (x, y, z) = self.seen(at).await?;
        self.client.click_block(x, y, z).await
    }

    async fn open(&self, at: Block, window: ContainerType) -> Result<u32> {
        self.click(at).await?;
        let is_open = |state: &ClientState| state.open_container.as_ref().is_some_and(|it| it.container_type == window);
        self.client.until(&format!("the {window:?} is open"), is_open).await?;
        let id = self.client.state().open_container.as_ref().context("it closed again")?.id;
        Ok(id.try_into()?)
    }

    /// The client must never get a block that its world can't have.
    async fn leave(self) -> Result<()> {
        let height = self.client.state().height_of(0);
        let blocks = self.client.packets::<UpdateBlockPacket>(Moment::START);
        let wrong = blocks.iter().find(|it| !height.has(it.block_position_y));
        ensure!(wrong.is_none(), "the client got {wrong:?}");
        self.client.leave().await;
        Ok(())
    }
}

const AIR: &str = "minecraft:air";

/// A floor at this height, with nothing on it
async fn build_floor(live: &Live, x: i32, y: i32) -> Result<()> {
    live.command(&format!("forceload add {} -16 {} 15", x - 16, x + 15)).await?;
    let ready = format!("execute if loaded {} {y} -16 if loaded {} {y} 15", x - 16, x + 15);
    live.server_says(&ready, "Test passed").await?;
    for (from, to, block) in [(y, y + 10, "air"), (y - 1, y - 1, "stone")] {
        live.paper.run(&format!("fill {} {from} -8 {} {to} 8 minecraft:{block}", x - 8, x + 8)).await?;
    }
    live.command(&format!("forceload remove {} -16 {} 15", x - 16, x + 15)).await?;
    Ok(())
}

/// Two players at the highest floor see the same world, and so does the server.
pub async fn build(live: &Live) -> Result<()> {
    build_and_play(live, 1000).await
}

/// The same where the client has another x, too, with `GEYSER_EXTRAS_FIX_DISTANCE_JITTER=true`
pub async fn build_far_away(live: &Live) -> Result<()> {
    build_and_play(live, 1_000_000).await
}

async fn build_and_play(live: &Live, x: i32) -> Result<()> {
    build_floor(live, x, TOP).await?;
    let steve = Player::join(live, "Steve", (x, TOP, 0)).await?;
    let offset = steve.offset().await?;
    ensure!(offset.1 == END + 64 - SHOWN, "the client has to see the highest blocks, but is moved by {offset:?}");
    let alex = Player::join(live, "Alex", (x + 3, TOP, 0)).await?;
    for (one, other) in [(&steve, "Alex"), (&alex, "Steve")] {
        let at = live.position(other).await?;
        let offset = one.offset().await?;
        let is_near = |state: &ClientState| {
            state.player(other).is_some_and(|it| {
                let seen = [it.position.x, it.position.y, it.position.z].map(f64::from);
                let expected = [offset.0, offset.1, offset.2].map(f64::from);
                (0..3).all(|i| (seen[i] + expected[i] - at[i]).abs() < 0.2)
            })
        };
        one.client.until(&format!("they see {other}"), is_near).await?;
    }

    // Breaking and placing
    let dirt = (x, TOP, 2);
    live.command(&format!("setblock {x} {TOP} 2 minecraft:dirt")).await?;
    steve.sees(dirt, "minecraft:dirt").await?;
    let (seen_x, seen_y, seen_z) = steve.seen(dirt).await?;
    steve.client.break_block(seen_x, seen_y, seen_z, 18);
    for player in [&steve, &alex] {
        player.sees(dirt, AIR).await?;
    }
    live.server_says(&format!("execute if block {x} {TOP} 2 minecraft:air"), "Test passed").await?;
    live.give(&steve.client, 1, "minecraft:oak_planks 3").await?;
    steve.client.hold(1).await?;
    steve.click((x + 1, TOP - 1, 2)).await?;
    for player in [&steve, &alex] {
        player.sees((x + 1, TOP, 2), "minecraft:oak_planks").await?;
    }
    live.server_says(&format!("execute if block {} {TOP} 2 minecraft:oak_planks", x + 1), "Test passed").await?;

    // Many at once, and up to the end of the world
    live.command(&format!("fill {} {} 3 {} {} 5 minecraft:emerald_block", x - 5, END - 20, x + 5, END - 1)).await?;
    steve.sees((x + 5, END - 1, 5), "minecraft:emerald_block").await?;
    steve.sees((x - 5, END - 20, 3), "minecraft:emerald_block").await?;
    live.command(&format!("fill {} {} 3 {} {} 5 minecraft:air", x - 5, END - 20, x + 5, END - 1)).await?;
    steve.sees((x + 5, END - 1, 5), AIR).await?;

    // A chest and a sign
    let chest = (x - 1, TOP, 2);
    live.command(&format!("setblock {} {TOP} 2 minecraft:chest", x - 1)).await?;
    live.command(&format!("item replace block {} {TOP} 2 container.4 with minecraft:apple 7", x - 1)).await?;
    steve.sees(chest, "minecraft:chest").await?;
    let window = steve.open(chest, ContainerType::Container).await?;
    steve.client.until("they see the apples", |state| state.slot(window, 4) == ("minecraft:apple", 7)).await?;
    steve.client.move_stack(slot_of_chest(4), own(12)).await?;
    live.has(&steve.client, 12, "id:\"minecraft:apple\",count:7").await?;
    steve.client.close_container().await?;
    let sign = steve.seen((x - 3, TOP, 2)).await?;
    let text = "front_text:{messages:[\"High up\",\"\",\"\",\"\"]}";
    live.command(&format!("setblock {} {TOP} 2 minecraft:oak_sign{{{text}}}", x - 3)).await?;
    let can_read = |state: &ClientState| {
        state.block_entities.get(&sign).is_some_and(|it| {
            format!("{it:?}").contains("High up")
                && (it.get_int("x"), it.get_int("y"), it.get_int("z")) == (Some(sign.0), Some(sign.1), Some(sign.2))
        })
    };
    steve.client.until("they can read the sign", can_read).await?;

    // What happens at the ground meanwhile is nothing that they see
    let since = steve.client.now();
    live.command(&format!("setblock {x} {GROUND} 0 minecraft:gold_block")).await?;
    live.command(&format!("setblock {x} {TOP} -3 minecraft:gold_block")).await?;
    steve.sees((x, TOP, -3), "minecraft:gold_block").await?;
    let gold = steve.seen((x, TOP, -3)).await?;
    let changed = steve.client.packets::<UpdateBlockPacket>(since);
    let is_gold = |it: &UpdateBlockPacket| (it.block_position_x, it.block_position_y, it.block_position_z) == gold;
    ensure!(changed.iter().all(is_gold), "they got {changed:?}");
    live.command(&format!("setblock {x} {GROUND} 0 minecraft:air")).await?;

    alex.leave().await?;
    steve.leave().await
}

/// Up as fast as with a trident, and down as somebody falls. The server must not notice more than that.
pub async fn climb_and_fall(live: &Live) -> Result<()> {
    const X: i32 = 2000;
    let steve = Player::join(live, "Steve", (X, GROUND, 0)).await?;
    ensure!(steve.offset().await? == (0, 0, 0), "at the ground everything is as usual");
    live.command("attribute Steve minecraft:fall_damage_multiplier base set 0").await?;

    let client = &steve.client;
    let in_world = |state: &ClientState| state.height_of(0).has(state.feet().y.floor() as i32);
    let mut last = f64::from(GROUND);
    // Above the end of the world the client has nothing, as without the option
    loop {
        for _ in 0..10 {
            let ticks = client.state().ticks;
            // The client goes on where a teleport put it
            client.state().position.y += 3.5;
            client.until("a tick", |state| state.ticks > ticks).await?;
            ensure!(in_world(&client.state()), "they flew to {:?}, where they have no world", client.state().feet());
        }
        let now = live.position("Steve").await?[1];
        ensure!(now > last && now < last + 80.0, "they flew from {last} to {now}");
        last = now;
        if now > f64::from(END - 50) {
            break;
        }
    }
    steve.offset().await?;
    let mut fell_to = live.position("Steve").await?[1];
    let up = client.state().teleports;

    client.wake_up();
    let deadline = Instant::now() + Duration::from_secs(45);
    while !client.state().body.as_ref().is_some_and(|it| it.on_ground) {
        ensure!(Instant::now() < deadline, "they still fall");
        ensure!(in_world(&client.state()), "they fell to {:?}, where they have no world", client.state().feet());
        let now = live.position("Steve").await?[1];
        ensure!(now <= fell_to + 0.01, "the server put them back from {fell_to} to {now}");
        fell_to = now;
        sleep(Duration::from_millis(50)).await;
    }
    let down = client.state().teleports - up;
    // One of them can be the one that the server corrects a step with that was too long
    ensure!((4..=9).contains(&down), "their heights moved {down} times on the way down");
    steve.is_at((X, GROUND, 0)).await?;
    ensure!(steve.offset().await? == (0, 0, 0), "at the ground everything is as usual again");
    steve.sees((X, GROUND - 1, 0), "minecraft:grass_block").await?;
    live.command("attribute Steve minecraft:fall_damage_multiplier base reset").await?;
    steve.leave().await
}

/// A happy ghast carries somebody over the border where the client gets other heights.
pub async fn vehicle(live: &Live) -> Result<()> {
    const X: i32 = 3000;
    const GHAST: &str = "minecraft:happy_ghast";
    let y = 442;
    build_floor(live, X, y).await?;
    let steve = Player::join(live, "Steve", (X, y, 0)).await?;
    let client = &steve.client;
    client.wake_up();
    lands(client).await?;
    // A ghast from an earlier run is only loaded now
    live.server_says("kill @e[type=!player]", "No entity was found").await?;
    client.until("nothing else is there", |state| state.entities.values().all(|it| it.player.is_some())).await?;
    ensure!(steve.offset().await? == (0, 0, 0), "there the client still sees everything");
    live.command(&format!(
        "summon minecraft:happy_ghast {}.5 {y} 0.5 \
         {{Tags:[\"live\"],equipment:{{body:{{id:\"minecraft:white_harness\",count:1}}}}}}",
        X + 4
    ))
    .await?;
    client.until("they see the ghast", |state| state.entities_of(GHAST).next().is_some()).await?;
    let id = {
        let state = client.state();
        let mut entities = state.entities.iter();
        *entities.find(|(_, it)| it.identifier == GHAST).context("it was just there")?.0
    };
    client.click_entity(id, EntityClick::Interact).await?;
    client.until("they sit on it", |state| state.vehicle.is_some()).await?;
    let teleports = |state: &ClientState| state.entities_of(GHAST).next().map(|it| it.position.y);
    let before = teleports(&client.state()).context("it is gone")?;
    let deadline = Instant::now() + Duration::from_secs(30);
    // The client learns of it because the ghast is somewhere else in its world
    while teleports(&client.state()).is_some_and(|it| it > before - 100.0) {
        if Instant::now() > deadline {
            bail!(
                "the client never gets other heights, the ghast is at {:?}",
                live.position("@e[type=happy_ghast]").await
            );
        }
        client.input(|input| input.input_data.extend([Input::Jumping, Input::JumpDown]));
        client.press(Keys::NONE, 1).await?;
    }
    client.press(Keys::NONE, 40).await?;
    ensure!(client.state().vehicle.is_some(), "they fell off");
    live.server_says("execute if data entity Steve RootVehicle", "Test passed").await?;
    let real = live.position("@e[type=happy_ghast,limit=1]").await?;
    let seen = teleports(&client.state()).context("it is gone")?;
    let by = (real[1] - f64::from(seen)).round() as i32;
    ensure!(by > 0 && by % 16 == 0, "it is at {real:?}, and at {seen} for the client");
    live.command("kill @e[type=happy_ghast]").await?;
    client.until("they are off", |state| state.vehicle.is_none()).await?;
    steve.go_to((X, y, 0)).await?;
    steve.leave().await
}

/// Between top and bottom, also several times at once
pub async fn teleports(live: &Live) -> Result<()> {
    const X: i32 = 4000;
    for y in [TOP, 700] {
        build_floor(live, X, y).await?;
    }
    let steve = Player::join(live, "Steve", (X, GROUND, 0)).await?;
    for y in [TOP, GROUND, 700, TOP, GROUND] {
        steve.go_to((X, y, 0)).await?;
    }
    for y in [TOP, GROUND, 700, GROUND, TOP, 700, GROUND] {
        live.command(&format!("tp Steve {X}.5 {y} 0.5")).await?;
    }
    // One block beside the others, so that it can't be one of them
    steve.go_to((X + 1, TOP, 0)).await?;
    // The server only believes a step if it has nothing to wait for
    let to = steve.client.state().feet();
    steve.client.walk_to(to.x + 2.0, to.z).await?;
    live.server_says("data get entity Steve Pos", &format!("[{}.5d, {TOP}.0d", X + 3)).await?;
    // Relative ones only say how far
    live.command(&format!("execute as Steve at @s run tp @s ~-2 ~{} ~", 700 - TOP)).await?;
    steve.is_at((X + 1, 700, 0)).await?;
    steve.leave().await
}

/// Dying at the top, and living on at the ground and at the top
pub async fn death(live: &Live) -> Result<()> {
    const X: i32 = 5000;
    build_floor(live, X, TOP).await?;
    let steve = Player::join(live, "Steve", (X, TOP, 0)).await?;
    for y in [GROUND, TOP] {
        live.command(&format!("spawnpoint Steve {X} {y} 0")).await?;
        steve.go_to((X, TOP, 0)).await?;
        live.command("kill Steve").await?;
        let has = |health| move |state: &ClientState| state.attributes.get("minecraft:health") == Some(&health);
        steve.client.until("they are dead", has(0.0)).await?;
        steve.client.respawn().await?;
        steve.client.until("they have full health", has(20.0)).await?;
        steve.is_at((X, y, 0)).await?;
        let to = steve.client.state().feet();
        steve.client.walk_to(to.x + 1.5, to.z).await?;
        let there = format!("execute if entity @a[name=Steve,x={}.5,y={y},z=0.5,distance=..1.0]", X + 2);
        live.server_says(&there, "Test passed").await?;
    }
    steve.leave().await
}

/// Another world and back to the top. The nether goes on above its roof, where the client otherwise has nothing.
pub async fn dimensions(live: &Live) -> Result<()> {
    const X: i32 = 7000;
    build_floor(live, X, TOP).await?;
    let steve = Player::join(live, "Steve", (X, TOP, 0)).await?;
    for y in [60, 200] {
        let run = "execute in minecraft:the_nether run";
        live.command(&format!("{run} forceload add {} 0 {} 8", X - 4, X + 4)).await?;
        for x in [X - 4, X + 4] {
            live.server_says(&format!("execute in minecraft:the_nether if loaded {x} {y} 0"), "Test passed").await?;
        }
        live.paper.run(&format!("{run} fill {} {y} 0 {} {} 8 minecraft:air", X - 4, X + 4, y + 3)).await?;
        live.paper.run(&format!("{run} fill {} {} 0 {} {} 8 minecraft:gold_block", X - 4, y - 1, X + 4, y - 1)).await?;
        live.command(&format!("{run} tp Steve {X}.5 {y} 4.5")).await?;
        let is_there = |state: &ClientState| state.dimension == 1 && !state.changes_dimension;
        steve.client.until("they are in the nether", is_there).await?;
        steve.is_at((X, y, 4)).await?;
        steve.sees((X, y - 1, 4), "minecraft:gold_block").await?;
        let is_moved = steve.offset().await?.1 != 0;
        ensure!(is_moved == (y == 200), "at {y} in the nether the heights are moved: {is_moved}");
        live.command(&format!("{run} forceload remove {} 0 {} 8", X - 4, X + 4)).await?;

        live.command(&format!("execute in minecraft:overworld run tp Steve {X}.5 {TOP} 0.5")).await?;
        let is_back = |state: &ClientState| state.dimension == 0 && !state.changes_dimension;
        steve.client.until("they are back", is_back).await?;
        steve.is_at((X, TOP, 0)).await?;
    }
    steve.leave().await
}

/// Somebody who was there when they left is there again, with everything that they built.
pub async fn come_back(live: &Live) -> Result<()> {
    const X: i32 = 8000;
    build_floor(live, X, TOP).await?;
    let steve = Player::join(live, "Steve", (X, TOP, 0)).await?;
    live.command(&format!("setblock {X} {TOP} 3 minecraft:diamond_block")).await?;
    steve.sees((X, TOP, 3), "minecraft:diamond_block").await?;
    steve.leave().await?;
    live.nobody_is_online().await?;
    let steve = Player { live, client: live.join("Steve").await? };
    steve.is_at((X, TOP, 0)).await?;
    steve.sees((X, TOP, 3), "minecraft:diamond_block").await?;
    steve.client.until("they have their items", |state| state.containers.contains_key(&INVENTORY)).await?;
    steve.leave().await
}
