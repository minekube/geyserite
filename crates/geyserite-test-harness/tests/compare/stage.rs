use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{NetworkStackLatencyPacket, TextPacket};
use bedrock_protocol_rs::BedrockPacket;
use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, Version, Watch};
use geyserite_test_harness::compare::Recording;
use geyserite_test_harness::Paper;
use tokio::time::sleep;

/// The height of the feet of somebody who stands on the grass of the flat world
pub const GROUND: i32 = -60;
/// What the server says when it has sent everything
const MARK: &str = "end of the step";
/// How long the server takes to send what a command changed, which it does at the end of a tick
const TICKS: Duration = Duration::from_millis(250);
/// A server that has not sent a chunk for so long has no more of them
const CHUNKS: Duration = Duration::from_millis(700);
/// How long a proxy takes for what it does on its own later
const LATE: Duration = Duration::from_millis(150);
/// What dies takes a second to go
pub const DYING: Duration = Duration::from_millis(1500);

/// Everything one of the proxies has to play a scenario
pub struct Stage<'a> {
    pub paper: &'a Paper,
    /// The one that is recorded
    pub proxy: SocketAddr,
    /// Players who join here are players of a Java server for the proxy that is recorded
    pub elsewhere: SocketAddr,
    /// The Java Geyser, one of the two
    original: SocketAddr,
    /// Of all players
    version: Version,
    recording: Mutex<Recording>,
    joined: Mutex<Vec<Watch>>,
}

impl<'a> Stage<'a> {
    pub fn new(paper: &'a Paper, version: Version, [proxy, elsewhere]: [SocketAddr; 2], original: SocketAddr) -> Self {
        Self { paper, proxy, elsewhere, original, version, recording: Mutex::default(), joined: Mutex::default() }
    }

    pub fn finish(self) -> (Recording, Vec<Watch>) {
        let joined = self.joined.into_inner().unwrap_or_else(PoisonError::into_inner);
        (self.recording.into_inner().unwrap_or_else(PoisonError::into_inner), joined)
    }

    /// Keeps all packets of these types, to print them later.
    pub fn show(&self, packets: &[&str]) {
        self.recording().shown = packets.iter().map(|packet| (*packet).to_owned()).collect();
    }

    fn recording(&self) -> MutexGuard<'_, Recording> {
        self.recording.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Joins and records it.
    pub async fn join(&self, name: &str) -> Result<Client> {
        let client = self.join_over(self.proxy, name).await?;
        self.joined.lock().unwrap_or_else(PoisonError::into_inner).push(client.watch());
        self.settle(&client).await?;
        // Whoever died in a scenario that failed is still dead, and gets no chunks
        if client.state().attributes.get("minecraft:health") == Some(&0.0) {
            client.respawn().await?;
        }
        self.all_chunks(&client).await;
        self.end_step(&client, "join").await?;
        Ok(client)
    }

    /// Somebody the recorded players see, but who is not recorded
    pub async fn join_over(&self, proxy: SocketAddr, name: &str) -> Result<Client> {
        let options = Options {
            server: proxy,
            transport: Transport::RakNet,
            version: self.version,
            keeps: Keeps::Everything,
            keeps_blocks: true,
            downloads_packs: false,
            is_original: proxy == self.original,
            answers_at_once: false,
        };
        let client = Client::join(Player::new(name), &options).await?;
        // If the scenario before ended while they were dead, they still are
        if self.is_dead(name).await? {
            client.respawn().await?;
        }
        Ok(client)
    }

    /// Joins, goes to a place and forgets what happened so far.
    pub async fn arrive(&self, name: &str, x: i32, z: i32) -> Result<Client> {
        let client = self.join(name).await?;
        self.go(&client, "minecraft:overworld", x, GROUND, z).await?;
        self.settle(&client).await?;
        self.recording().steps.clear();
        Ok(client)
    }

    /// Lets the server keep the land around a place, so that it can be changed before anybody comes. Otherwise only
    /// the first proxy would see how it becomes what it is.
    pub async fn keep(&self, x: i32) -> Result<()> {
        self.paper.run(&format!("forceload add {} -20 {} 20", x - 20, x + 20)).await?;
        Ok(())
    }

    /// Lets nobody die of what happens around them.
    pub async fn protect(&self, client: &Client) -> Result<()> {
        for effect in ["resistance", "fire_resistance"] {
            self.command(&format!("effect give {} minecraft:{effect} infinite 4 true", client.name())).await?;
        }
        Ok(())
    }

    /// Teleports somebody and records what they see there.
    pub async fn visit(&self, client: &Client, step: &str, dimension: &str, (x, y, z): (i32, i32, i32)) -> Result<()> {
        self.go(client, dimension, x, y, z).await?;
        self.end_step(client, step).await
    }

    async fn go(&self, client: &Client, dimension: &str, x: i32, y: i32, z: i32) -> Result<()> {
        let (to_x, to_z) = (x as f32 + 0.5, z as f32 + 0.5);
        let run = format!("execute in {dimension} run tp {} {to_x} {y} {to_z} 0 0", client.name());
        self.command(&run).await?;
        client
            .until_within(Duration::from_secs(40), &format!("they see everything around {x} {y} {z}"), |state| {
                let at = state.feet();
                let is_there = (at.x - to_x).abs() < 0.1 && (at.z - to_z).abs() < 0.1 && !state.changes_dimension;
                is_there
                    && (-4..=4).all(|dx| (-4..=4).all(|dz| state.chunks.contains_key(&((x >> 4) + dx, (z >> 4) + dz))))
            })
            .await?;
        // Empty chunks can come first
        self.all_chunks(client).await;
        Ok(())
    }

    /// Waits until the server sends no more chunks.
    pub async fn all_chunks(&self, client: &Client) {
        let count = || client.state().received.get("LevelChunk").copied();
        let mut last = None;
        while last != count() {
            last = count();
            sleep(CHUNKS).await;
        }
    }

    /// Runs commands and records what the client got because of them.
    pub async fn step(&self, client: &Client, name: &str, commands: &[impl AsRef<str>]) -> Result<()> {
        for command in commands {
            self.command(command.as_ref()).await?;
        }
        self.end_step(client, name).await
    }

    /// Records everything since the last step.
    pub async fn end_step(&self, client: &Client, name: &str) -> Result<()> {
        self.settle(client).await?;
        self.recording().end_step(client, name, is_part);
        Ok(())
    }

    /// Waits until the client has everything the server sent so far.
    pub async fn settle(&self, client: &Client) -> Result<()> {
        sleep(TICKS).await;
        let since = client.now();
        self.paper.run(&format!("tellraw {} \"{MARK}\"", client.name())).await?;
        client.packet::<TextPacket>(since, "the server says that the step is over", is_mark).await?;
        sleep(LATE).await;
        Ok(())
    }

    /// Runs a command that may fail, which is the same for both proxies.
    pub async fn command(&self, command: &str) -> Result<String> {
        let answer = self.paper.run(command).await.with_context(|| command.to_owned())?;
        self.recording().add_answer(command, &answer);
        Ok(answer)
    }

    /// Lets time go on by so many ticks while it is frozen, and waits for them however busy the machine is.
    pub async fn ticks(&self, count: u64) -> Result<()> {
        let start = self.time().await?;
        self.paper.run(&format!("tick step {count}")).await?;
        for _ in 0..200 {
            if self.time().await? >= start + count {
                // The players only hear of the last one in the tick after it
                sleep(Duration::from_millis(150)).await;
                return Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
        bail!("{count} ticks took more than ten seconds")
    }

    /// Lets the time of many ticks go by as fast as the server can.
    pub async fn sprint(&self, ticks: u64) -> Result<()> {
        let end = self.time().await? + ticks;
        self.paper.run(&format!("tick sprint {ticks}")).await?;
        for _ in 0..600 {
            if self.time().await? >= end {
                return Ok(());
            }
            sleep(Duration::from_millis(200)).await;
        }
        bail!("{ticks} ticks took more than two minutes")
    }

    /// In ticks, without those in which it was frozen
    pub async fn time(&self) -> Result<u64> {
        let answer = self.paper.run("time query gametime").await?;
        let digits: String = answer.chars().filter(char::is_ascii_digit).collect();
        digits.parse().with_context(|| format!("no time in {answer:?}"))
    }

    /// The client gets to know where the player died last. So whoever dies somewhere else does it here again.
    pub async fn die_at_home(&self, client: &Client) -> Result<()> {
        let name = client.name();
        self.paper.run(&format!("execute in minecraft:overworld run tp {name} 0.5 {GROUND} 0.5 0 0")).await?;
        // Nothing hurts somebody whose client still loads the world
        for tries in 1.. {
            self.paper.run(&format!("kill {name}")).await?;
            if self.is_dead(name).await? {
                break;
            }
            ensure!(tries < 100, "nothing can kill {name}");
            sleep(Duration::from_millis(100)).await;
        }
        client
            .until("they know that they are dead", |state| state.attributes.get("minecraft:health") == Some(&0.0))
            .await?;
        client.respawn().await?;
        // Whatever the server gives to somebody who is still dead is lost
        for _ in 0..100 {
            if !self.is_dead(name).await? {
                return Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
        bail!("{name} is still dead")
    }

    async fn is_dead(&self, name: &str) -> Result<bool> {
        Ok(self.paper.run(&format!("data get entity {name} Health")).await?.ends_with(" 0.0f"))
    }

    /// Lets somebody leave as they came, so that they join in the same way the next time.
    pub async fn leave(&self, client: Client) -> Result<()> {
        self.reset(client.name()).await?;
        self.log_out(client).await
    }

    /// Lets somebody leave where they are and with what they have.
    pub async fn log_out(&self, client: Client) -> Result<()> {
        let name = client.name().to_owned();
        client.leave().await;
        self.recording().forget(&name);
        for _ in 0..100 {
            if !self.paper.run("list").await?.contains(&name) {
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }

    /// Takes everything from all who were here. The server keeps what those have who lost the connection.
    pub async fn reset_all(&self) -> Result<()> {
        let names: BTreeSet<String> = {
            let joined = self.joined.lock().unwrap_or_else(PoisonError::into_inner);
            joined.iter().map(|it| it.name().to_owned()).collect()
        };
        for name in names {
            let is_there = self.paper.run("list").await?.contains(&name);
            let client = if is_there { None } else { Some(self.join_over(self.proxy, &name).await?) };
            self.reset(&name).await?;
            if let Some(client) = client {
                self.log_out(client).await?;
            }
        }
        Ok(())
    }

    pub async fn reset(&self, name: &str) -> Result<()> {
        for command in [
            format!("ride {name} dismount"),
            format!("gamemode survival {name}"),
            format!("effect clear {name}"),
            format!("clear {name}"),
            format!("recipe take {name} *"),
            format!("advancement revoke {name} everything"),
            format!("experience set {name} 0 levels"),
            format!("experience set {name} 0 points"),
            format!("deop {name}"),
            format!("execute in minecraft:overworld run tp {name} 0.5 {GROUND} 0.5 0 0"),
            format!("effect give {name} minecraft:saturation 1 20 true"),
            format!("effect give {name} minecraft:instant_health 1 20 true"),
        ] {
            self.command(&command).await?;
        }
        sleep(Duration::from_millis(1200)).await;
        Ok(())
    }
}

fn is_mark(packet: &TextPacket) -> bool {
    packet.message.contains(MARK) || packet.parameters.iter().any(|it| it.contains(MARK))
}

/// Without the end of the steps and what the proxies send all the time
fn is_part(packet: &dyn BedrockPacket) -> bool {
    let any = packet.as_any();
    !any.downcast_ref::<TextPacket>().is_some_and(is_mark) && !any.is::<NetworkStackLatencyPacket>()
}
