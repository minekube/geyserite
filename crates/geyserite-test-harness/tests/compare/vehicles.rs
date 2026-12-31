use std::time::Duration;

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{AddEntityPacket, PlayerAuthInputData, PlayerAuthInputPacket};
use geyserite_test_harness::client::{Client, EntityClick};
use tokio::time::sleep;

use crate::stage::{Stage, GROUND};

/// Where nothing else stands
const YARD: i32 = 5608;
const NO_ONE_LEFT: &str = "kill @e[type=!minecraft:player]";
/// Whoever gets off stands somewhere else, and falls for a moment
const FALL: Duration = Duration::from_millis(700);

/// Summons a mob or a vehicle that does nothing on its own.
fn summon(kind: &str, tag: &str, x: f32, data: &str) -> String {
    format!("summon minecraft:{kind} {} {GROUND} 2.5 {{NoAI:1b,Silent:1b,Tags:[\"{tag}\"]{data}}}", YARD as f32 + x)
}

fn mount(rider: &str, vehicle: &str) -> String {
    let named = |name: &str| {
        if name.starts_with(char::is_uppercase) {
            name.to_owned()
        } else {
            format!("@e[tag={name},limit=1]")
        }
    };
    format!("ride {} mount {}", named(rider), named(vehicle))
}

/// Runs commands that all have to work.
async fn step(stage: &Stage<'_>, steve: &Client, name: &str, commands: &[String]) -> Result<()> {
    for command in commands {
        let answer = stage.command(command).await?;
        ensure!(!answer.contains("<--[HERE]"), "{command}: {answer}");
    }
    sleep(FALL).await;
    stage.end_step(steve, name).await
}

async fn enter(stage: &Stage<'_>) -> Result<Client> {
    stage.keep(YARD).await?;
    // Horses would eat grass now and then
    stage.paper.run(&yard("dirt")).await?;
    let steve = stage.arrive("Steve", YARD, 0).await?;
    // The server pushes whoever stands in each other a bit more with every tick
    for command in ["team add still", "team modify still collisionRule never", "team join still Steve"] {
        stage.paper.run(command).await?;
    }
    step(stage, &steve, "an empty yard", &[NO_ONE_LEFT.to_owned()]).await?;
    Ok(steve)
}

fn yard(ground: &str) -> String {
    format!("fill {} {} -8 {} {} 12 minecraft:{ground} strict", YARD - 8, GROUND - 1, YARD + 8, GROUND - 1)
}

async fn leave(stage: &Stage<'_>, steve: Client) -> Result<()> {
    stage.paper.run("team remove still").await?;
    stage.leave(steve).await
}

/// Gets off and stands in the yard again.
fn all_off() -> Vec<String> {
    vec![NO_ONE_LEFT.to_owned(), format!("tp Steve {YARD}.5 {GROUND} 0.5 0 0")]
}

async fn lose(stage: &Stage<'_>, steve: &Client, kind: &str, name: &str) -> Result<()> {
    for command in all_off() {
        stage.command(&command).await?;
    }
    if kind.contains("nautilus") {
        // The breath it gives lasts for three seconds
        sleep(Duration::from_millis(3500)).await;
    }
    step(stage, steve, name, &[]).await
}

const SADDLE: &str = ",equipment:{saddle:{id:\"minecraft:saddle\",count:1}}";

/// Everything a player can sit on: gets on, gets off, and loses it
pub async fn every_vehicle(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let tame = format!(",Tame:1b{SADDLE}");
    let harness = ",equipment:{body:{id:\"minecraft:white_harness\",count:1}}";
    for (kind, data) in [
        ("oak_boat", ""),
        ("bamboo_raft", ""),
        ("oak_chest_boat", ""),
        ("minecart", ""),
        ("pig", SADDLE),
        ("strider", SADDLE),
        ("horse", &tame),
        ("donkey", &tame),
        ("skeleton_horse", &tame),
        ("zombie_horse", &tame),
        ("llama", &tame),
        ("camel", SADDLE),
        ("camel_husk", SADDLE),
        ("happy_ghast", harness),
        ("nautilus", &tame),
        ("zombie_nautilus", &tame),
        // Nobody rides them in the game, but commands can do it
        ("cow", ""),
        ("chicken", ""),
        ("ghast", ""),
        ("spider", ""),
        ("ender_dragon", ""),
        ("armor_stand", ""),
        ("shulker", ""),
        ("text_display", ""),
        ("interaction", ",width:2f,height:2f"),
        ("sulfur_cube", ""),
    ] {
        step(stage, &steve, &format!("a {kind}"), &[summon(kind, "mount", 0.5, data)]).await?;
        step(stage, &steve, &format!("gets on a {kind}"), &[mount("Steve", "mount")]).await?;
        // If the proxy moves it, the last move from the old place may come after that
        if !data.contains("saddle") && !data.contains("harness") && !kind.contains("boat") && !kind.contains("raft")
            || kind == "llama"
        {
            step(
                stage,
                &steve,
                &format!("is taken away on a {kind}"),
                &[format!("tp @e[tag=mount] {}.5 {GROUND} 4.5 80 0", YARD + 3)],
            )
            .await?;
        }
        step(stage, &steve, &format!("gets off a {kind}"), &["ride Steve dismount".to_owned()]).await?;
        step(stage, &steve, &format!("gets on a {kind} again"), &[mount("Steve", "mount")]).await?;
        lose(stage, &steve, kind, &format!("loses a {kind}")).await?;
    }
    leave(stage, steve).await
}

/// Goes from one vehicle to the next without getting off.
pub async fn changes(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let mut kinds = Vec::new();
    for (tag, kind, x, data) in [
        ("a", "oak_boat", -2.5, ""),
        ("b", "pig", 0.5, SADDLE),
        ("c", "minecart", 2.0, ""),
        ("d", "strider", 3.0, SADDLE),
    ] {
        let since = steve.now();
        step(stage, &steve, &format!("a {kind}"), &[summon(kind, tag, x, data)]).await?;
        let identifier = if kind == "oak_boat" { "minecraft:boat".to_owned() } else { format!("minecraft:{kind}") };
        let added = steve
            .packet::<AddEntityPacket>(since, &format!("the {kind} is there"), |it| it.identifier == identifier)
            .await?;
        kinds.push((kind, added.runtime_entity_id));
    }
    for index in [0, 1, 2, 3, 1, 0, 2, 1] {
        let (kind, id) = kinds[index];
        steve.click_entity(id, EntityClick::Interact).await?;
        sleep(FALL).await;
        stage.end_step(&steve, &format!("clicks on the {kind}")).await?;
    }
    // Both in the same tick
    step(stage, &steve, "stands", &["ride Steve dismount".to_owned()]).await?;
    stage.command("tick freeze").await?;
    for command in [mount("Steve", "a"), "ride Steve dismount".to_owned(), mount("Steve", "b")] {
        stage.command(&command).await?;
    }
    stage.command("tick unfreeze").await?;
    step(stage, &steve, "changes within a tick", &[]).await?;
    step(stage, &steve, "loses all of them", &all_off()).await?;
    leave(stage, steve).await
}

/// More than one in or on the same vehicle, and vehicles that ride others
pub async fn passengers(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let alex = stage.join_over(stage.elsewhere, "Alex").await?;
    let alex_waits = format!("tp Alex {}.5 {GROUND} 0.5 0 0", YARD + 2);
    stage.command(&alex_waits).await?;
    stage.paper.run("team join still Alex").await?;
    stage.settle(&alex).await?;
    stage.end_step(&steve, "Alex is there").await?;
    let harness = ",equipment:{body:{id:\"minecraft:white_harness\",count:1}}";
    for (kind, data) in [("oak_boat", ""), ("bamboo_raft", ""), ("camel", SADDLE), ("happy_ghast", harness)] {
        step(stage, &steve, &format!("a {kind} for two"), &[summon(kind, "mount", 0.5, data)]).await?;
        for riders in [["Steve", "Alex"], ["Alex", "Steve"]] {
            for (rider, other) in [(riders[0], ""), (riders[1], " too")] {
                step(
                    stage,
                    &steve,
                    &format!("{rider} gets on the {kind}{other}, {} first", riders[0]),
                    &[mount(rider, "mount")],
                )
                .await?;
            }
            for rider in riders {
                let off = [format!("ride {rider} dismount"), format!("tp {rider} {YARD}.5 {GROUND} 0.5 0 0")];
                step(stage, &steve, &format!("{rider} gets off the {kind}, {} first", riders[0]), &off).await?;
            }
        }
        step(stage, &steve, &format!("no {kind} for two"), &[all_off(), vec![alex_waits.clone()]].concat()).await?;
    }
    let mob = |tag: &str, kind: &str, data: &str| summon(kind, tag, 3.0, data);
    for (name, commands) in [
        (
            "a happy ghast with four",
            vec![
                summon("happy_ghast", "mount", 0.5, harness),
                mob("a", "zombie", ""),
                mob("b", "villager", ""),
                mount("Steve", "mount"),
                mount("Alex", "mount"),
                mount("a", "mount"),
                mount("b", "mount"),
            ],
        ),
        (
            "a boat with a cow",
            vec![
                summon("oak_boat", "mount", 0.5, ""),
                mob("a", "cow", ""),
                mount("a", "mount"),
                mount("Steve", "mount"),
            ],
        ),
        (
            "a boat with a baby",
            vec![
                summon("oak_boat", "mount", 0.5, ""),
                mob("a", "cow", ",Age:-24000"),
                mount("Steve", "mount"),
                mount("a", "mount"),
            ],
        ),
        (
            "a small horse",
            vec![
                summon(
                    "horse",
                    "mount",
                    0.5,
                    &format!(",Tame:1b,attributes:[{{id:\"minecraft:scale\",base:0.5}}]{SADDLE}"),
                ),
                mount("Steve", "mount"),
            ],
        ),
        (
            "a big pig",
            vec![
                summon("pig", "mount", 0.5, &format!(",attributes:[{{id:\"minecraft:scale\",base:2}}]{SADDLE}")),
                mount("Steve", "mount"),
            ],
        ),
        ("a pig that grows", vec!["attribute @e[tag=mount,limit=1] minecraft:scale base set 1".to_owned()]),
        ("a baby pig", vec![summon("pig", "mount", 0.5, ",Age:-24000"), mount("Steve", "mount")]),
        ("a baby pig that grew up", vec!["data merge entity @e[tag=mount,limit=1] {Age:0}".to_owned()]),
        ("a jockey", vec![summon("chicken", "a", 0.5, ""), mob("b", "zombie", ",IsBaby:1b"), mount("b", "a")]),
        (
            "a small rider",
            vec![
                summon("pig", "mount", 0.5, SADDLE),
                "attribute Steve minecraft:scale base set 0.5".to_owned(),
                mount("Steve", "mount"),
            ],
        ),
        ("a big rider", vec!["attribute Steve minecraft:scale base set 1.6".to_owned()]),
        ("a rider as before", vec!["attribute Steve minecraft:scale base reset".to_owned()]),
        (
            "a boat in a cart",
            vec![
                summon("minecart", "a", 0.5, ""),
                summon("oak_boat", "b", 2.0, ""),
                mount("b", "a"),
                mount("Steve", "b"),
            ],
        ),
        ("somebody on Alex", vec![mob("a", "parrot", ""), mount("a", "Alex")]),
        ("Steve on Alex", vec![mount("Steve", "Alex")]),
    ] {
        step(stage, &steve, name, &commands).await?;
        if !["a big pig", "a baby pig", "a small rider", "a big rider"].contains(&name) {
            let end = [vec!["ride Steve dismount".to_owned()], all_off(), vec![alex_waits.clone()]].concat();
            step(stage, &steve, &format!("after {name}"), &end).await?;
        }
    }
    stage.reset("Alex").await?;
    // The second proxy finds everything as the first one did
    stage.command(&alex_waits).await?;
    // Whoever leaves before their skin is there stays in the player list of the Java Geyser
    sleep(FALL).await;
    alex.leave().await;
    sleep(FALL).await;
    stage.end_step(&steve, "Alex left").await?;
    leave(stage, steve).await
}

/// Striders are warm on lava, and so are those who stand on them.
pub async fn striders(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let pool =
        |block: &str| format!("fill {} {} 6 {} {} 10 minecraft:{block}", YARD - 2, GROUND - 1, YARD + 2, GROUND - 1);
    let go = |who: &str, z: f32| format!("tp @e[tag={who}] {YARD}.5 {} {z}", GROUND as f32);
    let strider = |tag: &str, x: f32| {
        // Without AI it would never notice the lava
        format!("summon minecraft:strider {} {GROUND} 2.5 {{Silent:1b,Tags:[\"{tag}\"]{SADDLE},attributes:[{{id:\"minecraft:movement_speed\",base:0}}]}}", YARD as f32 + x)
    };
    step(stage, &steve, "lava", &[pool("lava")]).await?;
    step(stage, &steve, "a strider", &[strider("a", 0.5)]).await?;
    step(stage, &steve, "on lava", &[go("a", 8.5)]).await?;
    step(stage, &steve, "off lava", &[go("a", 2.5)]).await?;
    step(stage, &steve, "two more on it", &[strider("b", 2.0), strider("c", 3.5), mount("b", "a"), mount("c", "b")])
        .await?;
    step(stage, &steve, "three on lava", &[go("a", 8.5)]).await?;
    step(stage, &steve, "three off lava", &[go("a", 2.5)]).await?;
    step(stage, &steve, "three on lava again", &[go("a", 8.5)]).await?;
    let gone = "execute as @e[tag=a] on passengers run ride @s dismount".to_owned();
    step(stage, &steve, "without the lowest", &[gone, "kill @e[tag=a]".to_owned(), go("b", 2.5)]).await?;
    step(stage, &steve, "Steve on one of them", &["ride @e[tag=c,limit=1] dismount".to_owned(), mount("Steve", "b")])
        .await?;
    step(stage, &steve, "Steve on lava", &[go("b", 8.5)]).await?;
    step(stage, &steve, "Steve off lava", &[go("b", 2.5)]).await?;
    let end = [vec!["ride Steve dismount".to_owned()], all_off(), vec![pool("dirt")]].concat();
    step(stage, &steve, "no striders", &end).await?;
    leave(stage, steve).await
}

/// Rides ahead, backwards and to the side, inside of a fence. The client moves the boats and horses on
/// its own and says where they are, for everything else it only says what it wants.
pub async fn driving(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let fence = |block: &str| {
        let fill = |x: i32, z: i32, to_x: i32, to_z: i32| {
            format!("fill {} {GROUND} {z} {} {} {to_z} minecraft:{block}", YARD + x, YARD + to_x, GROUND + 5)
        };
        [fill(-5, -2, 5, -2), fill(-5, 10, 5, 10), fill(-5, -2, -5, 10), fill(5, -2, 5, 10)]
    };
    step(stage, &steve, "a fence", &fence("stone")).await?;
    let tame = format!(",Tame:1b{SADDLE}");
    let harness = ",equipment:{body:{id:\"minecraft:white_harness\",count:1}}";
    for (kind, data, predicts) in [
        ("oak_boat", "", true),
        ("oak_boat", "", false),
        ("horse", &tame, true),
        ("horse", &tame, false),
        ("camel", SADDLE, false),
        ("llama", &tame, true),
        ("happy_ghast", harness, false),
        ("nautilus", &tame, false),
    ] {
        let kind_name = if predicts { format!("{kind} that the client moves") } else { kind.to_owned() };
        let since = steve.now();
        step(stage, &steve, &format!("a {kind_name}"), &[summon(kind, "mount", 0.5, data)]).await?;
        let identifier = format!("minecraft:{}", kind.trim_start_matches("oak_"));
        let added = steve
            .packet::<AddEntityPacket>(since, &format!("the {kind} is there"), |it| it.identifier == identifier)
            .await?;
        let (id, start) = (added.unique_entity_id, added.position);
        let turned = if kind == "oak_boat" { 90.0 } else { 0.0 };
        // A real client says it from the first to the last moment
        let drive = move |input: &mut PlayerAuthInputPacket, motion, (x, z): (f32, f32)| {
            input.motion = motion;
            if predicts {
                input.input_data.insert(PlayerAuthInputData::InClientPredictedInVehicle);
                (input.predicted_vehicle, input.vehicle_rotation) = (id, (0.0, turned));
                input.position = (start.0 + x, start.1, start.2 + z);
            }
        };
        steve.keep_input(move |input| drive(input, (0.0, 0.0), (0.0, 0.0)));
        step(stage, &steve, &format!("gets on a {kind_name}"), &[mount("Steve", "mount")]).await?;
        let mut from = (0.0, 0.0);
        for (name, motion, to) in [
            ("ahead", (0.0, 1.0), (0.0, 5.0)),
            ("back", (0.0, -1.0), (0.0, 2.0)),
            ("to the side", (1.0, 0.0), (2.0, 2.0)),
        ] {
            // Long enough for all of them to come to the fence, except for the boats: they are too wide with the
            // Java Geyser, which only gives its rider the real size
            for tick in 1..=if kind == "oak_boat" { 60 } else { 100u8 } {
                let part = f32::from(tick.min(40)) / 40.0;
                let place = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
                steve.input(move |input| drive(input, motion, place));
            }
            steve.keep_input(move |input| drive(input, (0.0, 0.0), to));
            from = to;
            sleep(Duration::from_millis(5200)).await;
            step(stage, &steve, &format!("{name} with a {kind_name}"), &[]).await?;
        }
        steve.stop_input();
        step(stage, &steve, &format!("gets off a {kind_name}"), &["ride Steve dismount".to_owned()]).await?;
        lose(stage, &steve, kind, &format!("no {kind_name}")).await?;
    }
    step(stage, &steve, "no fence", &fence("air")).await?;
    leave(stage, steve).await
}
