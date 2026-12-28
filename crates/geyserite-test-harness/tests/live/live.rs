use std::sync::Mutex;
use std::time::Duration;

use anyhow::{anyhow, bail, ensure, Result};
use bedrock_protocol_rs::packet::{ContainerType, MovePlayerPacket};
use geyserite_test_harness::client::{
    own, Client, ClientState, Keeps, LostClient, Options, Player, Transport, Watch, INVENTORY, NEWEST, PATIENCE,
};
use geyserite_test_harness::process::is_original;
use geyserite_test_harness::{Geyserite, Paper};
use tokio::time::{sleep, Instant};

use crate::Scenario;

/// The height of the feet of somebody who stands on the grass of the flat world
pub const GROUND: i32 = -60;

/// The server, the proxy and everybody who joined in a scenario
pub struct Live {
    pub paper: Paper,
    pub proxy: Geyserite,
    joined: Mutex<Vec<Watch>>,
}

impl Live {
    pub async fn new(paper: Paper, proxy: Geyserite) -> Result<Self> {
        let live = Self { paper, proxy, joined: Mutex::default() };
        // Only what a scenario does may change the world
        for command in [
            "gamerule minecraft:spawn_mobs false",
            "gamerule minecraft:advance_time false",
            "gamerule minecraft:advance_weather false",
            "gamerule minecraft:random_tick_speed 0",
            "gamerule minecraft:natural_health_regeneration false",
            "time set noon",
        ] {
            live.command(command).await?;
        }
        Ok(live)
    }

    /// Runs a scenario and returns everything that is wrong afterwards.
    pub async fn check(&mut self, scenario: Scenario, longest: Duration) -> Vec<String> {
        let log_start = self.proxy.log_length();
        let mut problems = Vec::new();
        match tokio::time::timeout(longest, scenario(self)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => problems.push(format!("{error:#}")),
            Err(_) => problems.push(format!("not done after {longest:?}")),
        }
        // Scenarios may stop the time
        let _ = self.paper.run("tick unfreeze").await;
        // A scenario that fails leaves its clients behind
        let failed = !problems.is_empty();
        let joined = std::mem::take(self.joined.get_mut().unwrap());
        for watch in joined.iter().filter(|_| failed) {
            watch.close().await;
        }
        // The server would ask them the same whenever they join, and all scenarios after this one would fail with it
        for player in ["Alex", "Steve"].iter().filter(|_| failed) {
            let _ = self.paper.run(&format!("e2e forget {player}")).await;
        }
        if let Err(error) = self.nobody_is_online().await {
            problems.push(format!("{error:#}"));
        }
        if let Err(error) = self.proxy.only_has(0).await {
            problems.push(format!("{error:#}"));
        }
        for watch in joined {
            problems.extend(watch.problems().into_iter().map(|problem| format!("{}: {problem}", watch.name())));
        }
        problems.extend(errors(&self.proxy, log_start).into_iter().map(|line| format!("proxy: {line}")));
        if let Err(error) = self.proxy.ensure_running() {
            problems.push(format!("{error:#}"));
        }
        problems
    }

    pub async fn stop(mut self) -> Result<()> {
        self.proxy.stop().await
    }

    pub fn options(&self) -> Options {
        Options {
            server: self.proxy.address,
            transport: Transport::RakNet,
            version: NEWEST,
            keeps: Keeps::AllButChunks,
            keeps_blocks: true,
            downloads_packs: false,
            is_original: is_original(),
            answers_at_once: false,
        }
    }

    pub async fn join(&self, name: &str) -> Result<Client> {
        self.join_with(name, &self.options()).await
    }

    pub async fn join_with(&self, name: &str, options: &Options) -> Result<Client> {
        let client = Client::join(Player::new(name), options).await?;
        self.joined.lock().unwrap().push(client.watch());
        Ok(client)
    }

    /// Joins as a survival player with nothing, who stands on the ground at a place.
    pub async fn join_at(&self, name: &str, x: i32, z: i32) -> Result<Client> {
        self.join_at_with(name, &self.options(), x, z).await
    }

    pub async fn join_at_with(&self, name: &str, options: &Options, x: i32, z: i32) -> Result<Client> {
        let client = self.join_with(name, options).await?;
        self.command(&format!("gamemode survival {name}")).await?;
        self.paper.run(&format!("deop {name}")).await?;
        self.paper.run(&format!("effect clear {name}")).await?;
        for attribute in ["max_health", "attack_damage", "attack_speed", "knockback_resistance"] {
            self.command(&format!("attribute {name} minecraft:{attribute} base reset")).await?;
        }
        let health = format!("data get entity {name} Health");
        if !self.command(&health).await?.ends_with(": 20.0f") {
            self.command(&format!("effect give {name} minecraft:instant_health 1 10 true")).await?;
            self.server_says(&health, ": 20.0f").await?;
        }
        // The server remembers which slot they had
        if client.state().hotbar_slot != 0 {
            client.hold(0).await?;
        }
        self.teleport(&client, x, GROUND, z).await?;
        // Only now, as they may pick something up where the last scene ended
        self.paper.run(&format!("clear {name}")).await?;
        // What they had before may leave a moment later, and would take new items with it
        let has_nothing = |state: &ClientState| (0..36).all(|slot| state.slot(INVENTORY, slot).1 == 0);
        client.until("they have nothing from before", has_nothing).await?;
        Ok(client)
    }

    /// Lets the server teleport somebody into the middle of a block, and waits until they are there.
    pub async fn teleport(&self, client: &Client, x: i32, y: i32, z: i32) -> Result<()> {
        let (to_x, to_z) = (x as f32 + 0.5, z as f32 + 0.5);
        self.teleport_in(client, (to_x, y as f32, to_z)).await?;
        client
            .until(&format!("they are teleported to {x} {y} {z} and see the ground"), |state| {
                let at = state.feet();
                (at.x - to_x).abs() < 0.1
                    && (at.y - y as f32).abs() < 0.1
                    && (at.z - to_z).abs() < 0.1
                    && state.block(x, y - 1, z).is_some()
            })
            .await
    }

    /// The same for any point, also in the air or in water.
    pub async fn teleport_in(&self, client: &Client, (x, y, z): (f32, f32, f32)) -> Result<()> {
        let since = client.now();
        self.command(&format!("tp {} {x} {y} {z}", client.name())).await?;
        let own_id = client.state().runtime_id;
        client.packet::<MovePlayerPacket>(since, "they are teleported", |it| it.runtime_entity_id == own_id).await?;
        // The server ignores what they click before it knows that they are there
        client.answered(since).await
    }

    /// Where somebody is for the server
    pub async fn position(&self, selector: &str) -> Result<[f64; 3]> {
        position_in(&self.command(&format!("data get entity {selector} Pos")).await?)
    }

    /// Gives somebody an item into an empty slot. The hotbar comes first.
    pub async fn give(&self, client: &Client, slot: u8, item: &str) -> Result<()> {
        let name = if slot < 9 { format!("hotbar.{slot}") } else { format!("inventory.{}", slot - 9) };
        // What was there before is gone first. Who still sees it would take it for the new item, and the proxy ignores
        // clicks with something else in the hand than it knows, as Java does.
        self.command(&format!("item replace entity {} {name} with minecraft:air", client.name())).await?;
        client.until("the place is empty", |state| state.has(own(slot)).1 == 0).await?;
        self.command(&format!("item replace entity {} {name} with {item}", client.name())).await?;
        client.until(&format!("they have {item}"), |state| state.has(own(slot)).1 > 0).await
    }

    /// Waits until somebody has an item on the server, which is named by its data.
    pub async fn has(&self, client: &Client, slot: u8, item: &str) -> Result<()> {
        self.has_data(&format!("entity {} Inventory[{{Slot:{slot}b,{item}}}]", client.name())).await
    }

    pub async fn has_nothing(&self, client: &Client, slot: u8) -> Result<()> {
        self.has_no_data(&format!("entity {} Inventory[{{Slot:{slot}b}}]", client.name())).await
    }

    pub async fn has_data(&self, data: &str) -> Result<()> {
        let held = self.server_says(&format!("execute if data {data}"), "Test passed").await;
        self.explain(held, data).await
    }

    pub async fn has_no_data(&self, data: &str) -> Result<()> {
        let held = self.server_says(&format!("execute unless data {data}"), "Test passed").await;
        self.explain(held, data).await
    }

    /// Kills what an earlier run left behind. Whoever joins still sees it for a second, while it dies.
    pub async fn kill_leftovers(&self) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.paper.run("kill @e[tag=live]").await?.contains("No entity was found") {
            ensure!(Instant::now() < deadline, "the entities of an earlier run do not die");
            sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }

    /// Adds what the server has instead to an error.
    async fn explain(&self, result: Result<()>, data: &str) -> Result<()> {
        let Err(error) = result else { return Ok(()) };
        let whole = data.split_once('[').map_or(data, |(whole, _)| whole);
        let actual = self.paper.run(&format!("data get {whole}")).await?;
        Err(error.context(actual))
    }

    /// Places a block in front of somebody who stands at `x`, and opens it.
    pub async fn open(&self, client: &Client, x: i32, block: &str, window: ContainerType) -> Result<()> {
        self.command(&format!("setblock {x} {GROUND} 2 minecraft:{block}")).await?;
        client
            .until(&format!("there is {block}"), |state| {
                state.block(x, GROUND, 2).is_some_and(|it| it != "minecraft:air")
            })
            .await?;
        self.open_again(client, x, window).await
    }

    pub async fn open_again(&self, client: &Client, x: i32, window: ContainerType) -> Result<()> {
        client.click_block(x, GROUND, 2).await?;
        client
            .until(&format!("the {window:?} is open"), |state| {
                state.open_container.as_ref().is_some_and(|open| open.container_type == window)
            })
            .await
    }

    pub async fn join_to_vanish(&self, name: &str) -> Result<LostClient> {
        let client = LostClient::join(Player::new(name), &self.options()).await?;
        self.joined.lock().unwrap().push(client.watch());
        Ok(client)
    }

    /// Runs a command on the server that has to work.
    pub async fn command(&self, command: &str) -> Result<String> {
        let answer = self.paper.run(command).await?;
        for failure in [
            "Unknown or incomplete",
            "Incorrect argument",
            "<--[HERE]",
            "No entity was found",
            "No player was found",
            "is not loaded",
            "An unexpected error",
        ] {
            ensure!(!answer.contains(failure), "the server does not run \"{command}\": {answer}");
        }
        Ok(answer)
    }

    /// Asks the server until its answer contains something.
    pub async fn server_says(&self, command: &str, expected: &str) -> Result<()> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let answer = self.paper.run(command).await?;
            if answer.contains(expected) {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!("the server answers \"{answer}\" to \"{command}\" and not \"{expected}\"");
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn nobody_is_online(&self) -> Result<()> {
        self.server_says("list", "There are 0 of").await
    }
}

/// Reads the answer to `data get entity .. Pos`.
pub fn position_in(answer: &str) -> Result<[f64; 3]> {
    let numbers = answer.split_once('[').and_then(|(_, rest)| rest.split_once(']')).map(|(numbers, _)| numbers);
    let numbers: Vec<f64> = numbers
        .into_iter()
        .flat_map(|it| it.split(", "))
        .filter_map(|it| it.trim_end_matches('d').parse().ok())
        .collect();
    <[f64; 3]>::try_from(numbers).map_err(|_| anyhow!("the server says {answer}"))
}

/// The errors in the log of a proxy after the first lines
pub fn errors(proxy: &Geyserite, line: usize) -> Vec<String> {
    let is_error = |line: &String| line.contains(" ERROR] ") || line.contains("panicked at");
    proxy.log_since(line).into_iter().filter(is_error).collect()
}
