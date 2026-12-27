use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{bail, ensure, Result};
use geyserite_test_harness::client::{Client, ClientState, Keeps, Options, Player, Transport, Watch, NEWEST, PATIENCE};
use geyserite_test_harness::process::is_original;
use geyserite_test_harness::{Geyserite, Paper};
use tokio::time::{sleep, timeout, Instant};

use crate::containers::{Front, Network, Relay};
use crate::Scenario;

/// The height of the feet of somebody who stands on the ground of both servers
pub const GROUND: i32 = -60;
/// Switching takes a while, because the server configures the player and sends its chunks
pub const SWITCH_PATIENCE: Duration = Duration::from_secs(20);

/// One of the two servers behind the proxy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    One,
    Two,
}

impl Server {
    pub fn name(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Two => "two",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::One,
        }
    }

    /// What its whole world is made of, so that nobody can mistake one for the other
    pub fn ground(self) -> &'static str {
        match self {
            Self::One => "minecraft:grass_block",
            Self::Two => "minecraft:red_sandstone",
        }
    }
}

pub struct Stage {
    pub network: Network,
    pub front: Front,
    proxy: Geyserite,
    relay: Relay,
    /// Its binary, the directory of another one, and the config
    other: (PathBuf, PathBuf, String),
    joined: Mutex<Vec<Watch>>,
    /// The directory for what the clients of failed scenarios received
    packets: PathBuf,
}

impl Stage {
    pub async fn new(network: Network, front: Front, binary: &Path, directory: &Path) -> Result<Self> {
        let config = format!(
            "remote:
  address: 127.0.0.1
  port: {}
  auth-type: floodgate
advanced:
  floodgate-key-file: key.pem
  java:
    use-haproxy-protocol: true
  bedrock:
    validate-bedrock-login: false
    haproxy-protocol-whitelisted-ips: [\"127.0.0.1\"]
",
            front.port()?
        );
        std::fs::create_dir_all(directory)?;
        std::fs::copy(&network.key, directory.join("key.pem"))?;
        let proxy = Geyserite::start_with_config(binary, directory, &config, &[]).await?;
        let relay = Relay::start(proxy.address).await?;
        let other = (binary.to_owned(), directory.with_file_name("other-key"), config);
        let stage = Self {
            network,
            front,
            proxy,
            relay,
            other,
            joined: Mutex::default(),
            packets: directory.with_file_name("packets"),
        };
        // Only what a scenario does may change the worlds
        for server in [Server::One, Server::Two] {
            for command in [
                "gamerule minecraft:spawn_mobs false",
                "gamerule minecraft:advance_time false",
                "gamerule minecraft:advance_weather false",
                "gamerule minecraft:random_tick_speed 0",
                "time set noon",
                "weather clear",
            ] {
                stage.command(server, command).await?;
            }
        }
        Ok(stage)
    }

    /// Runs a scenario and returns everything that is wrong afterwards.
    pub async fn check(&mut self, name: &str, scenario: Scenario, longest: Duration) -> Vec<String> {
        let log_start = self.proxy.log_length();
        let mut problems = Vec::new();
        match timeout(longest, scenario(self)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => problems.push(format!("{error:#}")),
            Err(_) => problems.push(format!("not done after {longest:?}")),
        }
        let joined = std::mem::take(self.joined.get_mut().unwrap());
        // A scenario that fails leaves its clients behind
        for watch in joined.iter().filter(|_| !problems.is_empty()) {
            watch.close().await;
        }
        for server in [Server::One, Server::Two] {
            if let Err(error) = self.says(server, "list", "There are 0 of").await {
                problems.push(format!("server {}: {error:#}", server.name()));
            }
        }
        for watch in &joined {
            problems.extend(watch.problems().into_iter().map(|problem| format!("{}: {problem}", watch.name())));
        }
        for watch in joined {
            if !problems.is_empty() {
                let file = self.packets.join(format!("{name}-{}.txt", watch.name()).replace(':', "-"));
                if let Err(error) = watch.save_packets(&file) {
                    problems.push(format!("{error:#}"));
                }
            }
        }
        // Some scenarios stop servers, which is an error in the log for Java, too
        let is_gone = |line: &String| line.contains("Connection refused") || line.contains("doesn't answer anymore");
        let is_error = |line: &String| (line.contains(" ERROR] ") || line.contains("panicked at")) && !is_gone(line);
        let log = self.proxy.log_since(log_start);
        problems.extend(log.into_iter().filter(is_error).map(|line| format!("proxy: {line}")));
        if !matches!(self.proxy.is_running(), Ok(true)) {
            problems.push("the proxy does not run anymore".to_owned());
        }
        problems
    }

    /// One more proxy, whose Floodgate key is not that of the network
    pub async fn with_another_key(&self) -> Result<Geyserite> {
        let (binary, directory, config) = &self.other;
        std::fs::create_dir_all(directory)?;
        std::fs::write(directory.join("key.pem"), rand::random::<[u8; 16]>())?;
        // Players come to this one without a load balancer
        Geyserite::start_with_config(binary, directory, &config.replace("[\"127.0.0.1\"]", "[]"), &[]).await
    }

    pub fn save_log(&self, file: &Path) -> Result<()> {
        self.proxy.save_log(file)
    }

    /// The memory of the proxy in MiB
    pub async fn memory(&self) -> Result<f64> {
        self.proxy.memory().await
    }

    pub async fn stop(mut self) -> Result<()> {
        self.proxy.stop().await
    }

    pub fn paper(&self, server: Server) -> &Paper {
        match server {
            Server::One => &self.network.one,
            Server::Two => &self.network.two,
        }
    }

    pub fn options(&self) -> Options {
        Options {
            server: self.relay.address,
            transport: Transport::RakNet,
            version: NEWEST,
            keeps: Keeps::AllButChunks,
            keeps_blocks: true,
            downloads_packs: false,
            is_original: is_original(),
            answers_at_once: false,
        }
    }

    /// This transport does not come through the load balancer, which is only for UDP.
    pub fn nethernet(&self) -> Options {
        Options { server: self.proxy.address, transport: Transport::NetherNet, ..self.options() }
    }

    /// Joins, which leads to the first server.
    pub async fn join(&self, name: &str) -> Result<Client> {
        self.join_with(name, &self.options()).await
    }

    pub async fn join_with(&self, name: &str, options: &Options) -> Result<Client> {
        let client = Client::join(Player::new(name), options).await?;
        self.joined.lock().unwrap().push(client.watch());
        self.arrives(&client, Server::One).await?;
        Ok(client)
    }

    /// The name of a player on the servers
    pub fn name(&self, client: &Client) -> String {
        self.front.name_of(client.name())
    }

    /// Goes to a server with the command of the proxy, and waits until the player stands there.
    pub async fn switch(&self, client: &Client, to: Server) -> Result<()> {
        client.run(&format!("/server {}", to.name())).await?;
        self.arrives(client, to).await
    }

    /// Waits until a player is on a server, and sees its world and nothing of the other one.
    pub async fn arrives(&self, client: &Client, at: Server) -> Result<()> {
        let name = self.name(client);
        client
            .until_within(SWITCH_PATIENCE, &format!("they stand on the ground of {}", at.name()), |state| {
                !state.changes_dimension && below(state) == Some(at.ground())
            })
            .await?;
        self.says(at, "list", &name).await?;
        // The other one may be turned off
        if let Ok(answer) = self.paper(at.other()).run("list").await {
            ensure!(!answer.contains(&name), "{name} is still on the server {}: {answer}", at.other().name());
        }
        Ok(())
    }

    /// Runs a command on a server that has to work.
    pub async fn command(&self, server: Server, command: &str) -> Result<String> {
        let answer = self.paper(server).run(command).await?;
        for failure in
            ["Unknown or incomplete", "Incorrect argument", "<--[HERE]", "No entity was found", "No player was found"]
        {
            ensure!(!answer.contains(failure), "the server {} does not run \"{command}\": {answer}", server.name());
        }
        Ok(answer)
    }

    /// Asks a server until its answer contains something.
    pub async fn says(&self, server: Server, command: &str, expected: &str) -> Result<()> {
        self.says_within(PATIENCE, server, command, expected).await
    }

    pub async fn says_within(&self, patience: Duration, server: Server, command: &str, expected: &str) -> Result<()> {
        let deadline = Instant::now() + patience;
        loop {
            let answer = self.paper(server).run(command).await?;
            if answer.contains(expected) {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!("the server {} answers \"{answer}\" to \"{command}\" and not \"{expected}\"", server.name());
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Lets a server teleport somebody into the middle of a block, and waits until they are there.
    pub async fn teleport(&self, server: Server, client: &Client, x: i32, y: i32, z: i32) -> Result<()> {
        let (to_x, to_z) = (x as f32 + 0.5, z as f32 + 0.5);
        self.command(server, &format!("tp {} {to_x} {y} {to_z}", self.name(client))).await?;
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
}

/// The block under the feet, if its chunk is there
pub fn below(state: &ClientState) -> Option<&str> {
    let at = state.feet();
    // Whoever flies or falls is still above the same ground
    let y = (at.y.floor() as i32 - 1).min(GROUND - 1);
    state.block(at.x.floor() as i32, y, at.z.floor() as i32)
}

/// Why somebody had to leave, once they have
pub async fn reason(client: &Client, patience: Duration) -> Result<String> {
    let deadline = Instant::now() + patience;
    loop {
        let reason = client.state().ended.clone();
        if let Some(reason) = reason {
            return Ok(reason);
        }
        ensure!(Instant::now() < deadline, "{} is still there after {patience:?}", client.name());
        sleep(Duration::from_millis(50)).await;
    }
}
