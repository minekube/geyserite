//! Players go from one server of the network to the other

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    AbilityCommandPermission, ContainerType, ModalFormCancelReason, ModalFormResponsePacket, TextPacket,
};
use geyserite_test_harness::client::{Client, ClientState, EntityClick, Keeps, Moment, Options, Screen, INVENTORY};
use tokio::time::{sleep, Duration, Instant};

use crate::stage::{Server, Stage, GROUND, SWITCH_PATIENCE};

const DIAMONDS: (&str, u16) = ("minecraft:diamond", 7);

/// Both servers are different in everything a server can decide.
pub async fn there_and_back(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for round in 1..=3 {
        looks(&steve, "survival mode", 0, 8).await?;
        plays(stage, Server::One, &steve, round).await?;
        stage.switch(&steve, Server::Two).await?;
        looks(&steve, "creative mode", 1, 13).await?;
        plays(stage, Server::Two, &steve, round).await?;
        // Only this server has this dimension, which is lower
        stage.command(Server::Two, &format!("execute in geyserite:low run tp {name} 8.5 4 8.5")).await?;
        steve
            .until("they stand on the ground of the low dimension", |state| {
                !state.changes_dimension
                    && (state.feet().y - 4.0).abs() < 0.01
                    && state.block(8, 3, 8) == Some("minecraft:prismarine")
            })
            .await?;
        stage.command(Server::Two, &format!("execute in minecraft:overworld run tp {name} 8.5 {GROUND} 8.5")).await?;
        stage.arrives(&steve, Server::Two).await?;
        stage.switch(&steve, Server::One).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn over_nethernet(stage: &Stage) -> Result<()> {
    let steve = stage.join_with("Steve", &stage.nethernet()).await?;
    for round in 1..=3 {
        for to in [Server::Two, Server::One] {
            stage.switch(&steve, to).await?;
            plays(stage, to, &steve, round).await?;
        }
    }
    steve.leave().await;
    Ok(())
}

/// The view distances of the servers are 4 and 8, but a square of chunks for Java and a circle for Bedrock.
async fn looks(client: &Client, name: &str, game_type: i32, view_distance: i32) -> Result<()> {
    client.until(&format!("they are in {name}"), |state| state.game_type == game_type).await?;
    client
        .until(&format!("they see {view_distance} chunks far"), |state| state.screen.view_distance == view_distance)
        .await
}

/// Walks, talks and changes a block, and the server knows of all of it.
async fn plays(stage: &Stage, on: Server, client: &Client, round: i32) -> Result<()> {
    let name = stage.name(client);
    stage.teleport(on, client, 8, GROUND, 8).await?;
    client.walk_to(10.5, 8.5).await?;
    stage.says(on, &format!("data get entity {name} Pos"), "[10.5").await?;

    let block = (12, GROUND, 8);
    stage.command(on, &format!("setblock 12 {GROUND} 8 minecraft:air")).await?;
    stage.command(on, &format!("item replace entity {name} hotbar.2 with minecraft:gold_block 9")).await?;
    client.until("they have gold", |state| state.slot(INVENTORY, 2).0 == "minecraft:gold_block").await?;
    client.hold(2).await?;
    client.click_block(block.0, block.1 - 1, block.2).await?;
    client
        .until("they placed the gold", |state| state.block(block.0, block.1, block.2) == Some("minecraft:gold_block"))
        .await?;
    stage.says(on, &format!("execute if block 12 {GROUND} 8 minecraft:gold_block"), "Test passed").await?;
    stage.command(on, &format!("clear {name}")).await?;
    client.until("their gold is gone", |state| state.slot(INVENTORY, 2).0 == "minecraft:air").await?;

    let since = client.now();
    stage.command(on, &format!("tellraw {name} \"round {round} on {}\"", on.name())).await?;
    reads(client, since, &format!("round {round} on {}", on.name())).await
}

pub async fn reads(client: &Client, since: Moment, text: &str) -> Result<()> {
    let has = |it: &TextPacket| it.message.contains(text) || it.parameters.iter().any(|it| it.contains(text));
    client.packet::<TextPacket>(since, &format!("they read \"{text}\""), has).await.map(drop)
}

/// Whoever comes from a server that shows everything it can looks like somebody who comes from an
/// empty one.
pub async fn leaves_nothing_behind(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let result = nothing_stays(stage, &steve).await;
    // The next scenario has to start with an empty server, too, also after a failure
    if crate::stage::below(&steve.state()) != Some(Server::One.ground()) {
        stage.switch(&steve, Server::One).await?;
    }
    let hidden = hide_everything(stage, &stage.name(&steve)).await;
    result.and(hidden)?;
    steve
        .until("everything is gone", |it| {
            it.screen.effects.is_empty() && it.screen.boss_bars.is_empty() && !it.screen.rains
        })
        .await?;
    steve.leave().await;
    Ok(())
}

async fn nothing_stays(stage: &Stage, steve: &Client) -> Result<()> {
    let fresh = stage.join("Fresh").await?;
    stage.switch(&fresh, Server::Two).await?;
    let alex = stage.join("Alex").await?;
    let (steves, alexs) = (stage.name(steve), stage.name(&alex));
    let one = |command: String| async move { stage.command(Server::One, &command).await };
    stage.command(Server::Two, &format!("gamemode survival {}", stage.name(&fresh))).await?;

    let everybodys = steve.state().screen.commands.len();
    for command in [
        "bossbar add test:old \"Old boss\"".to_owned(),
        format!("bossbar set test:old players {steves}"),
        "scoreboard objectives add old dummy \"Old objective\"".to_owned(),
        "scoreboard objectives setdisplay sidebar old".to_owned(),
        "scoreboard objectives setdisplay list old".to_owned(),
        "scoreboard objectives setdisplay below_name old".to_owned(),
        format!("scoreboard players set {steves} old 5"),
        "scoreboard players set Nobody old 3".to_owned(),
        "team add old".to_owned(),
        format!("team join old {steves}"),
        "team modify old prefix \"Old \"".to_owned(),
        format!("title {steves} times 0 2000 0"),
        format!("title {steves} subtitle \"Old subtitle\""),
        format!("title {steves} title \"Old title\""),
        format!("title {steves} actionbar \"Old action bar\""),
        format!("effect give {steves} minecraft:speed infinite 2"),
        format!("effect give {steves} minecraft:night_vision infinite"),
        format!("attribute {steves} minecraft:max_health base set 40"),
        format!("attribute {steves} minecraft:scale base set 2"),
        format!("damage {steves} 4 minecraft:generic"),
        format!("experience set {steves} 7 levels"),
        format!("give {steves} minecraft:diamond 7"),
        format!("op {steves}"),
        "weather thunder".to_owned(),
        "time set midnight".to_owned(),
        format!("execute at {steves} run summon minecraft:pig ~2 ~ ~ {{NoAI:1b,CustomName:\"Old pig\"}}"),
    ] {
        one(command).await?;
    }
    type Shown = fn(&ClientState) -> bool;
    let shown: [(&str, Shown); 8] = [
        ("the boss bar", |it| it.screen.boss_bars.values().any(|it| it.contains("Old boss"))),
        // The one below names is a part of the entities
        ("two objectives", |it| it.screen.objectives.len() == 2),
        ("two effects", |it| it.screen.effects.len() == 2),
        ("rain", |it| it.screen.rains),
        ("thunder", |it| it.screen.thunders),
        ("diamonds", |it| it.slot(INVENTORY, 0) == DIAMONDS),
        ("that they are an operator", is_operator),
        ("the pig", |it| it.entities_of("minecraft:pig").any(|it| it.name_tag().contains("Old pig"))),
    ];
    for (what, is_there) in shown {
        steve.until(&format!("they see {what} of the server one"), is_there).await?;
    }
    steve.until("they see the title of the server one", |state| state.screen.title.contains("Old title")).await?;
    steve.until("they see Alex", |state| state.player(&alexs).is_some()).await?;

    // Paper makes them on another thread, so they come later
    steve.until("they get the commands of an operator", |it| it.screen.commands.len() > everybodys).await?;
    stage.switch(steve, Server::Two).await?;
    stage.command(Server::Two, &format!("gamemode survival {steves}")).await?;
    steve.until("they lose the commands of an operator", |it| it.screen.commands.len() <= everybodys).await?;
    // What comes with the next tick has to be there, too
    sleep(Duration::from_secs(1)).await;
    let same = |name: &str, old: String, new: String| {
        ensure!(old == new, "{name} is not that of a new player:\n  old: {old}\n  new: {new}");
        Ok(())
    };
    let mut wrong = Vec::new();
    {
        let (old, new) = (steve.state(), fresh.state());
        // The titles go away on their own
        let screen = |it: &Screen| {
            format!(
                "{:#?}",
                Screen { title: String::new(), subtitle: String::new(), action_bar: String::new(), ..it.clone() }
            )
        };
        let attributes = |it: &ClientState| {
            let mut all: Vec<_> = it.attributes.iter().map(|(name, value)| format!("{name}={value}")).collect();
            all.sort();
            all.join(" ")
        };
        let has = |it: &ClientState| {
            format!("{:?}", (0..36).map(|slot| it.slot(INVENTORY, slot).0.to_owned()).collect::<Vec<_>>())
        };
        let entities = |it: &ClientState| {
            let mut all: Vec<_> =
                it.entities.values().map(|it| format!("{} {}", it.identifier, it.name_tag())).collect();
            all.retain(|it| !it.starts_with("minecraft:player"));
            all.sort();
            all.join(", ")
        };
        for (name, old, new) in [
            ("what they see on the screen", screen(&old.screen), screen(&new.screen)),
            ("their attributes", attributes(&old), attributes(&new)),
            ("their inventory", has(&old), has(&new)),
            ("the entities around them", entities(&old), entities(&new)),
            ("their flags", format!("{:?}", old.metadata.flags), format!("{:?}", new.metadata.flags)),
            ("what they may do", is_operator(&old).to_string(), is_operator(&new).to_string()),
        ] {
            if let Err(error) = same(name, old, new) {
                wrong.push(error.to_string());
            }
        }
        if old.players.values().any(|it| it.name == alexs) {
            wrong.push("Alex is still in the player list".to_owned());
        }
        if [&old.screen.title, &old.screen.subtitle, &old.screen.action_bar].iter().any(|it| !it.is_empty()) {
            println!("        the title is still there: {:?}", old.screen.title);
        }
    }
    ensure!(wrong.is_empty(), "{}", wrong.join("\n"));

    // And everything comes back
    stage.switch(steve, Server::One).await?;
    for (what, is_there) in shown {
        steve.until(&format!("they see {what} of the server one again"), is_there).await?;
    }
    for client in [alex, fresh] {
        client.leave().await;
    }
    Ok(())
}

async fn hide_everything(stage: &Stage, player: &str) -> Result<()> {
    let mut result = Ok(());
    for command in [
        "bossbar remove test:old",
        "scoreboard objectives remove old",
        "team remove old",
        &format!("deop {player}"),
        &format!("clear {player}"),
        &format!("effect clear {player}"),
        &format!("attribute {player} minecraft:max_health base reset"),
        &format!("attribute {player} minecraft:scale base reset"),
        "weather clear",
        "time set noon",
        "kill @e[type=minecraft:pig]",
    ] {
        result = result.and(stage.command(Server::One, command).await.map(drop));
    }
    result
}

fn is_operator(state: &ClientState) -> bool {
    state.abilities.as_ref().is_some_and(|it| it.command_permission != AbilityCommandPermission::Any)
}

/// A chest and a form do not stay open, and the ones of the next server open.
pub async fn with_everything_open(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for (from, item) in
        [(Server::One, "minecraft:apple"), (Server::Two, "minecraft:bread"), (Server::One, "minecraft:apple")]
    {
        stage.teleport(from, &steve, 20, GROUND, 8).await?;
        stage.command(from, &format!("setblock 20 {GROUND} 10 minecraft:chest")).await?;
        stage.command(from, &format!("item replace block 20 {GROUND} 10 container.4 with {item} 7")).await?;
        steve.until("the chest is there", |state| state.block(20, GROUND, 10) == Some("minecraft:chest")).await?;
        steve.click_block(20, GROUND, 10).await?;
        let is_open = |state: &ClientState| {
            let id = state.open_container.as_ref().filter(|it| it.container_type == ContainerType::Container)?.id;
            Some(state.slot(id as u32, 4) == (item, 7))
        };
        steve.until(&format!("they see the {item} in the chest"), |state| is_open(state) == Some(true)).await?;
        stage.switch(&steve, from.other()).await?;
        steve.until("the chest is closed", |state| state.open_container.is_none()).await?;
        ensure!(steve.state().slot(INVENTORY, 4).0 == "minecraft:air", "they have an item of the chest");
        stage.command(from, &format!("setblock 20 {GROUND} 10 minecraft:air")).await?;

        let on = from.other();
        let since = steve.now();
        let dialog = r#"{"type":"minecraft:notice","title":"Read this"}"#;
        stage.command(on, &format!("dialog show {name} {dialog}")).await?;
        let form: bedrock_protocol_rs::packet::ModalFormRequestPacket =
            steve.packet(since, "the dialog is shown", |_| true).await?;
        stage.switch(&steve, from).await?;
        // The player can still click on what is not there anymore
        let packet = ModalFormResponsePacket {
            form_id: form.form_id,
            form_data: None,
            cancel_reason: Some(ModalFormCancelReason::UserClosed),
        };
        steve.send(&packet).await?;
        plays(stage, from, &steve, 0).await?;
        stage.switch(&steve, from.other()).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn while_riding(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for on in [Server::One, Server::Two, Server::One] {
        stage.teleport(on, &steve, 40, GROUND, 8).await?;
        stage.command(on, &format!("clear {name}")).await?;
        stage.command(on, &format!(
            "summon minecraft:horse 41.5 {GROUND} 10.5 {{Tame:1b,NoAI:1b,equipment:{{saddle:{{id:\"minecraft:saddle\"}}}}}}"
        ))
        .await?;
        steve.until("they see the horse", |state| state.entities_of("minecraft:horse").next().is_some()).await?;
        let horse = steve.state().entities.iter().find(|(_, it)| it.identifier == "minecraft:horse").map(|(id, _)| *id);
        steve.click_entity(horse.context("the horse ran away")?, EntityClick::Interact).await?;
        steve.until("they sit on the horse", |state| state.vehicle.is_some()).await?;
        stage.switch(&steve, on.other()).await?;
        ensure!(steve.state().vehicle.is_none(), "they still sit on the horse of the server {}", on.name());
        plays(stage, on.other(), &steve, 0).await?;
        // The server keeps the horse with whoever sat on it
        stage.switch(&steve, on).await?;
        steve.until("they sit on the horse again", |state| state.vehicle.is_some()).await?;
        stage.command(on, &format!("ride {name} dismount")).await?;
        steve.until("they stand next to the horse", |state| state.vehicle.is_none()).await?;
        stage.command(on, "kill @e[type=minecraft:horse]").await?;
        plays(stage, on, &steve, 0).await?;
        stage.switch(&steve, on.other()).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn while_dead(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    let health = |state: &ClientState| state.attributes.get("minecraft:health").copied().unwrap_or_default();
    for on in [Server::One, Server::Two] {
        // Nobody can die on Paper before their game says that it has loaded
        for _ in 0..20 {
            stage.command(on, &format!("kill {name}")).await?;
            if steve
                .until_within(Duration::from_millis(500), "they are dead", |state| health(state) == 0.0)
                .await
                .is_ok()
            {
                break;
            }
        }
        steve.until("they are dead", |state| health(state) == 0.0).await?;
        stage.switch(&steve, on.other()).await?;
        steve.until("they are alive on the other server", |state| health(state) == 20.0).await?;
        plays(stage, on.other(), &steve, 0).await?;

        // They are still dead where they died
        steve.run(&format!("/server {}", on.name())).await?;
        steve.until_within(SWITCH_PATIENCE, "they are dead again", |state| health(state) == 0.0).await?;
        stage.says(on, "list", &name).await?;
        steve.respawn().await?;
        steve.until("they have full health", |state| health(state) == 20.0).await?;
        stage.arrives(&steve, on).await?;
        plays(stage, on, &steve, 0).await?;
        stage.switch(&steve, on.other()).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn between_dimensions(stage: &Stage) -> Result<()> {
    const DIMENSIONS: [(&str, i32); 3] =
        [("minecraft:overworld", 0), ("minecraft:the_nether", 1), ("minecraft:the_end", 2)];
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    let block =
        |server: Server| if server == Server::One { "minecraft:quartz_block" } else { "minecraft:emerald_block" };
    for server in [Server::One, Server::Two] {
        for (dimension, _) in DIMENSIONS {
            let run = format!("execute in {dimension} run");
            stage.command(server, &format!("{run} forceload add 64 0 79 15")).await?;
            stage.says(server, &format!("execute in {dimension} if loaded 72 99 8"), "Test passed").await?;
            stage.command(server, &format!("{run} fill 64 99 0 79 99 15 {}", block(server))).await?;
            stage.command(server, &format!("{run} fill 64 100 0 79 103 15 minecraft:air")).await?;
        }
    }
    let stands = |state: &ClientState, server: Server, id: i32| {
        !state.changes_dimension
            && state.dimension == id
            && (state.feet().y - 100.0).abs() < 0.01
            && state.block(72, 99, 8) == Some(block(server))
    };
    for (one, one_id) in DIMENSIONS {
        stage.command(Server::One, &format!("execute in {one} run tp {name} 72.5 100 8.5")).await?;
        steve.until(&format!("they are in {one}"), |state| stands(state, Server::One, one_id)).await?;
        for (two, two_id) in DIMENSIONS {
            steve.run("/server two").await?;
            stage.says(Server::Two, "list", &name).await?;
            stage.command(Server::Two, &format!("execute in {two} run tp {name} 72.5 100 8.5")).await?;
            steve
                .until_within(SWITCH_PATIENCE, &format!("they came from {one} to {two}"), |state| {
                    stands(state, Server::Two, two_id)
                })
                .await?;
            // Now they come from where they were the last time
            for server in [Server::One, Server::Two, Server::One] {
                let (dimension, id) = if server == Server::One { (one, one_id) } else { (two, two_id) };
                steve.run(&format!("/server {}", server.name())).await?;
                steve
                    .until_within(
                        SWITCH_PATIENCE,
                        &format!("they are in {dimension} of {} again", server.name()),
                        |state| stands(state, server, id),
                    )
                    .await?;
            }
        }
    }
    for server in [Server::Two, Server::One] {
        steve.run(&format!("/server {}", server.name())).await?;
        stage.says(server, "list", &name).await?;
        stage.command(server, &format!("execute in minecraft:overworld run tp {name} 8.5 {GROUND} 8.5")).await?;
        // A command during the switch would be lost
        stage.arrives(&steve, server).await?;
        for (dimension, _) in DIMENSIONS {
            stage.command(server, &format!("execute in {dimension} run forceload remove 64 0 79 15")).await?;
            stage.command(server, "fill 64 99 0 79 99 15 minecraft:air").await?;
        }
    }
    steve.leave().await;
    Ok(())
}

pub async fn while_chunks_load(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for round in 1..=4 {
        for on in [Server::One, Server::Two] {
            // Nobody waits until the chunks there are loaded
            stage.command(on, &format!("tp {name} {}.5 {GROUND} 8.5", round * 5000)).await?;
            stage.switch(&steve, on.other()).await?;
        }
    }
    let far = |state: &ClientState| state.chunks.keys().filter(|(x, _)| (x - 20_000 / 16).abs() > 12).count();
    steve.until("there are no chunks of other places", |state| far(state) == 0).await?;
    stage.teleport(Server::One, &steve, 8, GROUND, 8).await?;
    plays(stage, Server::One, &steve, 0).await?;
    steve.leave().await;
    Ok(())
}

/// The next switch starts as soon as the last server has the player.
pub async fn quickly(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for pause in [0, 100, 250] {
        for _ in 0..5 {
            for to in [Server::Two, Server::One] {
                // A command during the last switch is lost, Java Geyser does not send it either
                let asked = Instant::now();
                loop {
                    steve.run(&format!("/server {}", to.name())).await?;
                    if stage.says_within(Duration::from_secs(2), to, "list", &name).await.is_ok() {
                        break;
                    }
                    ensure!(
                        asked.elapsed() < SWITCH_PATIENCE,
                        "they do not get to the server {} with pauses of {pause} ms",
                        to.name()
                    );
                }
                sleep(Duration::from_millis(pause)).await;
            }
        }
        stage.arrives(&steve, Server::One).await.with_context(|| format!("with pauses of {pause} ms"))?;
        plays(stage, Server::One, &steve, pause as i32).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn thirty_times(stage: &Stage) -> Result<()> {
    /// A switch keeps nothing, but the allocator does
    const MAX_GROWTH: f64 = 10.0;
    let steve = stage.join_with("Steve", &Options { keeps: Keeps::Nothing, ..stage.options() }).await?;
    let mut samples = Vec::new();
    for _ in 0..30 {
        let on = if samples.len() % 2 == 0 { Server::Two } else { Server::One };
        stage.switch(&steve, on).await?;
        samples.push(stage.memory().await?);
    }
    let average = |samples: &[f64]| samples.iter().sum::<f64>() / samples.len() as f64;
    let (before, after) = (average(&samples[8..14]), average(&samples[24..]));
    println!("        Memory of the proxy in MiB: {before:.1} after 10 switches, {after:.1} after 30");
    ensure!(after - before < MAX_GROWTH, "the memory grows with every switch: {samples:.1?}");
    steve.leave().await;
    Ok(())
}
