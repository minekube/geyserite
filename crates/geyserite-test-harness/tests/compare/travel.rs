use std::time::Duration;

use anyhow::{ensure, Result};
use geyserite_test_harness::client::Client;
use tokio::time::sleep;

use crate::stage::{Stage, GROUND};

const OVERWORLD: &str = "minecraft:overworld";
const NETHER: &str = "minecraft:the_nether";
const END: &str = "minecraft:the_end";
/// Where the portals stand. A block in the nether is eight in the overworld.
const GATE: i32 = 6400;
const NETHER_GATE: i32 = GATE / 8;
const NETHER_FLOOR: i32 = 60;
/// The platform of obsidian on which everybody arrives in the end
const END_PLATFORM: (i32, i32, i32) = (100, 49, 0);
const NOBODY_ELSE: &str = "kill @e[type=!minecraft:player]";
/// A player who just came out of a portal can not use another one at once
const AFTER_PORTAL: Duration = Duration::from_millis(1500);
/// The weather changes a bit with each of 100 ticks
const WEATHER: Duration = Duration::from_millis(5500);

fn within(dimension: &str, command: &str) -> String {
    format!("execute in {dimension} run {command}")
}

/// Two portals that lead to each other, and an end without a dragon, which would fly another way each time
pub async fn build_portals(stage: &Stage<'_>) -> Result<()> {
    let (x, near, far) = (NETHER_GATE, NETHER_GATE - 8, NETHER_GATE + 8);
    let gate = |x: i32, y: i32, z: i32| {
        [
            format!("fill {} {} {z} {} {} {z} minecraft:obsidian", x - 1, y - 1, x + 2, y + 3),
            format!("fill {x} {y} {z} {} {} {z} minecraft:nether_portal[axis=x]", x + 1, y + 2),
        ]
    };
    let mut commands = vec![
        "gamerule minecraft:players_nether_portal_default_delay 10".to_owned(),
        format!("forceload add {} 0 {} 0", GATE - 8, GATE + 8),
        within(NETHER, &format!("forceload add {near} -8 {far} 8")),
    ];
    commands.extend(gate(GATE, GROUND, 2));
    commands.push(format!("setblock {} {GROUND} 2 minecraft:end_portal", GATE + 5));
    let room = [
        format!("fill {near} {} -8 {far} {} 8 minecraft:netherrack", NETHER_FLOOR - 1, NETHER_FLOOR + 9),
        format!("fill {} {NETHER_FLOOR} -7 {} {} 7 minecraft:air", near + 1, far - 1, NETHER_FLOOR + 8),
    ];
    commands.extend(room.into_iter().chain(gate(x, NETHER_FLOOR, 0)).map(|command| within(NETHER, &command)));
    for command in commands {
        let answer = stage.command(&command).await?;
        ensure!(!answer.contains("<--[HERE]") && !answer.contains("not loaded"), "{command}: {answer}");
    }

    let steve = stage.arrive("Steve", 0, 0).await?;
    stage.command("gamemode spectator Steve").await?;
    // Brewing stands show bottles that they don't have until somebody was there. And the mobs that came with the land
    // would do something else each time.
    let places = [("compare:blocks", (200, 80, 200)), (NETHER, (x, NETHER_FLOOR, 4)), (END, (END_PLATFORM.0, 80, 0))];
    for (dimension, place) in places {
        stage.visit(&steve, "a place", dimension, place).await?;
        stage.command(NOBODY_ELSE).await?;
    }
    stage.command("gamemode survival Steve").await?;
    if stage.command("data get entity Steve seenCredits").await?.contains("1b") {
        // An earlier scenario built everything
        return stage.leave(steve).await;
    }
    // The lava of the new land flows for minutes
    stage.command("gamemode spectator Steve").await?;
    stage.visit(&steve, "new land", NETHER, (x, NETHER_FLOOR, 4)).await?;
    stage.sprint(12_000).await?;
    stage.command(NOBODY_ELSE).await?;
    for (x, z) in [(100, 0), (0, 0)] {
        stage.command("gamemode spectator Steve").await?;
        stage.visit(&steve, "the end", END, (x, 80, z)).await?;
    }
    stage.command("kill @e[type=minecraft:ender_dragon]").await?;
    // Its death takes ten seconds and leaves the way out
    sleep(Duration::from_secs(14)).await;
    stage.command(NOBODY_ELSE).await?;
    let (x, y, z) = END_PLATFORM;
    stage
        .command(&within(
            END,
            &format!("fill {} {} {} {} {} {} minecraft:obsidian", x - 2, y - 1, z - 2, x + 2, y - 1, z + 2),
        ))
        .await?;
    stage.command(&within(END, &format!("setblock {x} {y} {} minecraft:end_portal", z + 5))).await?;
    let gateway = format!("minecraft:end_gateway{{Age:300L,ExactTeleport:1b,exit_portal:[I;{x},{y},{}]}}", z - 1);
    stage.command(&within(END, &format!("setblock {} {y} {z} {gateway}", x + 5))).await?;
    stage.command("gamemode survival Steve").await?;

    // From here the server counts the credits as seen. It never asks for them: 26.4 always says that they
    // were seen before, so Java Geyser shows them to nobody either.
    enter(stage, &steve, END, (x, y, z + 5)).await?;
    arrives(stage, &steve, 0).await?;
    stage.leave(steve).await
}

/// Puts somebody into a portal.
async fn enter(stage: &Stage<'_>, client: &Client, dimension: &str, (x, y, z): (i32, i32, i32)) -> Result<()> {
    stage.command(&within(dimension, &format!("tp {} {x}.5 {y} {z}.5 0 0", client.name()))).await?;
    Ok(())
}

/// Waits until somebody is in a dimension and sees it.
async fn arrives(stage: &Stage<'_>, client: &Client, dimension: i32) -> Result<()> {
    client
        .until_within(Duration::from_secs(40), &format!("they are in the dimension {dimension}"), |state| {
            let at = (state.position.x.floor() as i32 >> 4, state.position.z.floor() as i32 >> 4);
            state.dimension == dimension && !state.changes_dimension && state.chunks.contains_key(&at)
        })
        .await?;
    stage.all_chunks(client).await;
    Ok(())
}

/// To the nether and the end and back, with everything a player carries
pub async fn portals(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", GATE, -5).await?;
    let carries = [
        "item replace entity Steve hotbar.0 with minecraft:diamond_pickaxe[damage=9]",
        "item replace entity Steve inventory.5 with minecraft:apple 5",
        "item replace entity Steve armor.head with minecraft:iron_helmet",
        "item replace entity Steve weapon.offhand with minecraft:shield",
        "experience set Steve 3 levels",
        "effect give Steve minecraft:night_vision infinite 0 true",
        "effect give Steve minecraft:speed infinite 1",
        "attribute Steve minecraft:max_health base set 30",
        "attribute Steve minecraft:scale base set 1.5",
        "attribute Steve minecraft:gravity base set 0.04",
        "attribute Steve minecraft:bounciness base set 0.5",
        "bossbar add compare:way \"Way\"",
        "bossbar set compare:way players Steve",
        "scoreboard objectives add way dummy \"Way\"",
        "scoreboard objectives setdisplay sidebar way",
        "scoreboard players set Steve way 1",
        "weather rain",
    ];
    stage.step(&steve, "carries things", &carries).await?;

    enter(stage, &steve, OVERWORLD, (GATE, GROUND, 2)).await?;
    arrives(stage, &steve, 1).await?;
    stage.end_step(&steve, "goes into the nether").await?;
    stage.step(&steve, "it rains elsewhere", &["weather thunder", "weather clear"]).await?;
    let place = format!("{} {NETHER_FLOOR} 5", NETHER_GATE + 4);
    let blocks = [
        within(NETHER, &format!("setblock {place} minecraft:chest")),
        within(NETHER, &format!("summon minecraft:zombified_piglin {place} {{NoAI:1b,Silent:1b}}")),
        within(NETHER, &format!("setblock {place} minecraft:air")),
        "kill @e[type=minecraft:zombified_piglin]".to_owned(),
    ];
    // One after the other, as all changes of a tick come together
    for command in blocks {
        stage.step(&steve, &format!("in the nether: {command}"), &[command]).await?;
    }

    enter(stage, &steve, NETHER, (NETHER_GATE + 4, NETHER_FLOOR, -4)).await?;
    sleep(AFTER_PORTAL).await;
    stage.end_step(&steve, "is beside the portal").await?;
    enter(stage, &steve, NETHER, (NETHER_GATE, NETHER_FLOOR, 0)).await?;
    arrives(stage, &steve, 0).await?;
    stage.end_step(&steve, "comes back from the nether").await?;

    // Nobody can use another portal before they left the one they came out of
    enter(stage, &steve, OVERWORLD, (GATE + 3, GROUND, -3)).await?;
    sleep(AFTER_PORTAL).await;
    stage.end_step(&steve, "is beside the portal at home").await?;
    enter(stage, &steve, OVERWORLD, (GATE + 5, GROUND, 2)).await?;
    arrives(stage, &steve, 2).await?;
    stage.end_step(&steve, "goes into the end").await?;
    let (x, y, z) = END_PLATFORM;
    sleep(AFTER_PORTAL).await;
    enter(stage, &steve, END, (x + 5, y, z)).await?;
    sleep(AFTER_PORTAL).await;
    stage.all_chunks(&steve).await;
    stage.end_step(&steve, "goes through a gateway").await?;
    enter(stage, &steve, END, (x, y, z + 5)).await?;
    arrives(stage, &steve, 0).await?;
    stage.end_step(&steve, "comes back from the end").await?;

    let ends = [
        "attribute Steve minecraft:max_health base reset",
        "attribute Steve minecraft:scale base reset",
        "attribute Steve minecraft:gravity base reset",
        "attribute Steve minecraft:bounciness base reset",
        "bossbar remove compare:way",
        "scoreboard objectives remove way",
        "effect clear Steve",
    ];
    stage.step(&steve, "carries nothing", &ends).await?;
    stage.leave(steve).await
}

/// Without portals, also between two worlds of the same kind, and what death does far from home
pub async fn teleports(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let nether = (NETHER_GATE + 4, NETHER_FLOOR, 4);
    for command in ["weather thunder", "effect give Steve minecraft:haste infinite 0"] {
        stage.command(command).await?;
    }
    sleep(WEATHER).await;
    stage.end_step(&steve, "rain and an effect").await?;
    stage.visit(&steve, "another overworld", "compare:blocks", (200, 80, 200)).await?;
    stage.visit(&steve, "back in the rain", OVERWORLD, (0, GROUND, 0)).await?;
    stage.command("weather clear").await?;
    sleep(WEATHER).await;
    stage.end_step(&steve, "no rain").await?;
    stage.visit(&steve, "the nether", NETHER, nether).await?;
    stage.visit(&steve, "from the nether into the end", END, END_PLATFORM).await?;
    stage.visit(&steve, "from the end into the nether", NETHER, nether).await?;
    stage.step(&steve, "sneaks", &["gamemode creative Steve"]).await?;
    stage.visit(&steve, "a creative player in the overworld", OVERWORLD, (0, GROUND, 0)).await?;
    stage.visit(&steve, "a creative player in the nether", NETHER, nether).await?;
    stage.step(&steve, "is mortal again", &["gamemode survival Steve"]).await?;
    stage.step(&steve, "dies in the nether", &["kill Steve"]).await?;
    steve.respawn().await?;
    arrives(stage, &steve, 0).await?;
    stage.end_step(&steve, "is alive at home").await?;
    // The other proxy shall also tell of a death in the overworld at first
    stage.step(&steve, "dies at home", &["kill Steve"]).await?;
    steve.respawn().await?;
    arrives(stage, &steve, 0).await?;
    stage.leave(steve).await
}

/// Goes from one dimension to the next with something they ride or sit in.
pub async fn riders(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let (x, y, z) = (NETHER_GATE + 4, NETHER_FLOOR, 4);
    for (name, data) in
        [("pig", "equipment:{saddle:{id:\"minecraft:saddle\",count:1}},"), ("oak_boat", ""), ("minecart", "")]
    {
        let sits = [
            format!("summon minecraft:{name} 0.5 {GROUND} 3.5 {{{data}NoAI:1b,Silent:1b,Tags:[\"mount\"]}}"),
            "ride Steve mount @e[tag=mount,limit=1]".to_owned(),
        ];
        stage.step(&steve, &format!("sits on a {name}"), &sits).await?;
        stage.command(&within(NETHER, &format!("tp @e[tag=mount] {x}.5 {y} {z}.5"))).await?;
        arrives(stage, &steve, 1).await?;
        stage.end_step(&steve, &format!("goes into the nether on a {name}")).await?;
        stage.command(&within(OVERWORLD, &format!("tp @e[tag=mount] 0.5 {GROUND} 3.5"))).await?;
        arrives(stage, &steve, 0).await?;
        stage.end_step(&steve, &format!("comes back on a {name}")).await?;
        stage.step(&steve, &format!("the {name} is gone"), &["ride Steve dismount", "kill @e[tag=mount]"]).await?;
        stage.visit(&steve, &format!("is at the beginning after the {name}"), OVERWORLD, (0, GROUND, 0)).await?;
    }
    stage.leave(steve).await
}

/// Sees somebody else go through a portal and follows them.
pub async fn together(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", GATE, -5).await?;
    for (name, proxy) in [("Alex", stage.proxy), ("Herobrine", stage.elsewhere)] {
        let other = stage.join_over(proxy, name).await?;
        stage.command(&format!("item replace entity {name} armor.chest with minecraft:golden_chestplate")).await?;
        enter(stage, &other, OVERWORLD, (GATE + 3, GROUND, -3)).await?;
        stage.settle(&other).await?;
        stage.end_step(&steve, &format!("{name} is there")).await?;
        enter(stage, &other, OVERWORLD, (GATE, GROUND, 2)).await?;
        arrives(stage, &other, 1).await?;
        stage.end_step(&steve, &format!("{name} is in the nether")).await?;
        enter(stage, &steve, OVERWORLD, (GATE, GROUND, 2)).await?;
        arrives(stage, &steve, 1).await?;
        stage.end_step(&steve, &format!("follows {name}")).await?;
        for (client, x) in [(&other, NETHER_GATE + 4), (&steve, NETHER_GATE + 6)] {
            enter(stage, client, NETHER, (x, NETHER_FLOOR, -4)).await?;
        }
        sleep(AFTER_PORTAL).await;
        stage.end_step(&steve, &format!("both stand in the nether, {name} too")).await?;
        enter(stage, &other, NETHER, (NETHER_GATE, NETHER_FLOOR, 0)).await?;
        arrives(stage, &other, 0).await?;
        stage.end_step(&steve, &format!("{name} goes home")).await?;
        enter(stage, &steve, NETHER, (NETHER_GATE, NETHER_FLOOR, 0)).await?;
        arrives(stage, &steve, 0).await?;
        stage.end_step(&steve, &format!("comes home after {name}")).await?;
        stage.reset(name).await?;
        other.leave().await;
        sleep(Duration::from_millis(500)).await;
        stage.end_step(&steve, &format!("{name} left")).await?;
        enter(stage, &steve, OVERWORLD, (GATE, GROUND, -5)).await?;
        sleep(AFTER_PORTAL).await;
        stage.end_step(&steve, &format!("stands alone after {name}")).await?;
    }
    stage.leave(steve).await
}

/// Comes back to where they left: into the nether and into the end.
pub async fn joins_elsewhere(stage: &Stage<'_>) -> Result<()> {
    for (name, dimension, place) in
        [("the nether", NETHER, (NETHER_GATE + 4, NETHER_FLOOR, 4)), ("the end", END, END_PLATFORM)]
    {
        let steve = stage.arrive("Steve", 0, 0).await?;
        stage.visit(&steve, &format!("goes to {name}"), dimension, place).await?;
        stage.log_out(steve).await?;
        let steve = stage.join("Steve").await?;
        stage.visit(&steve, &format!("goes home from {name}"), OVERWORLD, (0, GROUND, 0)).await?;
        stage.leave(steve).await?;
    }
    Ok(())
}
