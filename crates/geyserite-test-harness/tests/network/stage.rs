use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Of about 700 logins at a Velocity that just started, Floodgate lost one
const MOST_LOST_LOGINS: usize = 2;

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
    /// How many logins Floodgate on Velocity lost in all scenarios
    lost_logins: AtomicUsize,
    /// Whether the scenario took the proxy down that Geyserite connects to
    front_was_down: AtomicBool,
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
            lost_logins: AtomicUsize::new(0),
            front_was_down: AtomicBool::new(false),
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
        let front_was_down = std::mem::take(self.front_was_down.get_mut());
        let is_gone = |line: &String| {
            line.contains("Connection refused")
                || line.contains("doesn't answer anymore")
                || front_was_down && is_reset_ping(line)
        };
        let is_error = |line: &String| (line.contains(" ERROR] ") || line.contains("panicked at")) && !is_gone(line);
        let log = self.proxy.log_since(log_start);
        problems.extend(log.into_iter().filter(is_error).map(|line| format!("proxy: {line}")));
        if !matches!(self.proxy.is_running(), Ok(true)) {
            problems.push("the proxy does not run anymore".to_owned());
        }
        problems
    }

    /// Takes the proxy down that Geyserite connects to, until [`Self::front_is_back`].
    pub async fn front_goes_down(&self, says_goodbye: bool) -> Result<()> {
        self.front_was_down.store(true, Ordering::Relaxed);
        let service = self.front.service();
        if says_goodbye {
            self.network.stop(service).await
        } else {
            self.network.kill(service).await
        }
    }

    pub async fn front_is_back(&self) -> Result<()> {
        self.network.start_again(self.front.service()).await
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
        let client = match Client::join(Player::new(name), options).await {
            Ok(client) => client,
            Err(error) if self.lost_the_login(name, &error).await? => {
                println!("        Velocity lost the login of {name}, who joins again: {error:#}");
                Client::join(Player::new(name), options).await?
            }
            Err(error) => return Err(error),
        };
        self.joined.lock().unwrap().push(client.watch());
        self.arrives(&client, Server::One).await?;
        Ok(client)
    }

    /// Whether Floodgate on Velocity lost the login of somebody after it had read their handshake, which happens
    /// now and then while Velocity is still new or has no processor. No proxy in front of it can prevent that.
    ///
    /// Floodgate holds the login back in its `PacketBlocker` while another thread decrypts the handshake. That one lets
    /// everything through again before Velocity has handled the handshake, so Velocity can take the login for one more
    /// handshake and close the connection, or the login stays in the queue for ever. Velocity says neither to the
    /// player nor in its log. So it only counts if its log has the player from Floodgate, but not from Velocity, which
    /// it never does if a server is not there. A wrong login of ours would look the same. But it would be wrong again
    /// when they join again, and if that only happens at times, there are soon more than the few that Floodgate loses.
    async fn lost_the_login(&self, name: &str, error: &anyhow::Error) -> Result<bool> {
        let error = format!("{error:#}");
        let is_silent = error.contains("the server said: End of stream") || error.contains("but not after");
        if self.front != Front::Velocity || !is_silent {
            return Ok(false);
        }
        let log = self.network.log(self.front.service(), 60).await?;
        Ok(ends_before_velocity(&log, &self.front.name_of(name))
            && self.lost_logins.fetch_add(1, Ordering::Relaxed) < MOST_LOST_LOGINS)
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

/// Whether the last login of a player in the log of Velocity only got as far as Floodgate
fn ends_before_velocity(log: &str, name: &str) -> bool {
    let of_floodgate = format!("Floodgate player who is logged in as {name} ");
    let of_velocity = format!("[connected player] {name} (");
    let last = log.lines().rfind(|line| line.contains(&of_floodgate) || line.contains(&of_velocity));
    last.is_some_and(|line| line.contains(&of_floodgate))
}

/// Whether Geyserite asked for the MOTD while Docker listened already, but nobody behind it. Docker takes such a
/// connection and resets it. That is an error in the log of Java, too, which only is silent if nobody listens at all:
/// `GeyserLegacyPingPassthrough.run`.
fn is_reset_ping(line: &str) -> bool {
    let cause = line.split_once("IO error while trying to use legacy ping passthrough").map(|(_, cause)| cause);
    // Java writes the cause into the next line
    cause.is_some_and(|it| it.is_empty() || it.contains("Connection reset by peer") || it.contains("Broken pipe"))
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
