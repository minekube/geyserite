//! A network of servers in containers: Velocity and Gate in front of the same two Paper servers.
//! `e2e/network` describes them.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use geyserite_core::network::downstream::proxy_protocol_header;
use tokio::net::UdpSocket;
use tokio::process::Command;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, Instant};

use geyserite_test_harness::process::{free_port, port_from, repository};
use geyserite_test_harness::Paper;

const PATIENCE: Duration = Duration::from_secs(120);

/// The proxy that Geyserite connects to
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    Velocity,
    Gate,
}

impl Front {
    pub fn service(self) -> &'static str {
        match self {
            Self::Velocity => "velocity",
            Self::Gate => "gate",
        }
    }

    /// The name a player from Bedrock has on the servers. Java allows no spaces and 16 characters.
    pub fn name_of(self, player: &str) -> String {
        let prefix = match self {
            Self::Velocity => '.',
            Self::Gate => '_',
        };
        format!("{prefix}{player}").replace(' ', "_").chars().take(16).collect()
    }

    /// For Floodgate, where each connection starts with the address of the player
    pub fn port(self) -> Result<u16> {
        match self {
            Self::Velocity => port_from("GEYSERITE_NETWORK_VELOCITY", 25653),
            Self::Gate => port_from("GEYSERITE_NETWORK_GATE_BEDROCK", 25655),
        }
    }

    fn is_ready(self, log: &str) -> bool {
        log.contains(match self {
            Self::Velocity => "Done (",
            Self::Gate => "geyser integration started",
        })
    }
}

pub struct Network {
    pub one: Paper,
    pub two: Paper,
    /// Of Floodgate, made only for this network
    pub key: PathBuf,
}

impl Network {
    /// Starts everything with new worlds, or uses what runs if it may.
    pub async fn start(directory: &Path, reuses: bool) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let key = directory.join("key.pem");
        let is_new = !reuses || !key.exists();
        if is_new {
            Self::remove(directory).await?;
            std::fs::write(&key, rand::random::<[u8; 16]>())?;
        }
        compose(&key, &["up", "-d", "one", "two", "velocity", "gate"]).await?;
        let console = |variable, port| anyhow::Ok(SocketAddr::from((Ipv4Addr::LOCALHOST, port_from(variable, port)?)));
        // Players only reach them through a proxy, so they have no port of their own
        let (one, two, (), ()) = tokio::try_join!(
            Paper::wait_for(0, console("GEYSERITE_NETWORK_RCON_ONE", 25651)?),
            Paper::wait_for(0, console("GEYSERITE_NETWORK_RCON_TWO", 25652)?),
            until_ready(&key, Front::Velocity),
            until_ready(&key, Front::Gate),
        )?;
        for paper in [&one, &two] {
            // It is still there if the servers ran before
            if paper.run("received-messages nobody").await?.contains("Unknown") {
                install_plugin(&key, directory).await?;
                paper.run("bukkit:reload confirm").await?;
            }
        }
        Ok(Self { one, two, key })
    }

    pub async fn remove(directory: &Path) -> Result<()> {
        compose(&directory.join("key.pem"), &["--profile", "java", "down", "--volumes"]).await.map(drop)
    }

    /// Ends one of the containers as if its machine was turned off.
    pub async fn kill(&self, service: &str) -> Result<()> {
        compose(&self.key, &["kill", service]).await.map(drop)
    }

    /// Lets one of the containers tell everybody that it stops.
    pub async fn stop(&self, service: &str) -> Result<()> {
        compose(&self.key, &["stop", service]).await.map(drop)
    }

    pub async fn start_again(&self, service: &str) -> Result<()> {
        compose(&self.key, &["start", service]).await?;
        match service {
            "one" => self.one.is_back().await,
            "two" => self.two.is_back().await,
            "velocity" => until_ready(&self.key, Front::Velocity).await,
            _ => until_ready(&self.key, Front::Gate).await,
        }
    }

    /// What one of the containers logged in the last seconds
    pub async fn log(&self, service: &str, seconds: u64) -> Result<String> {
        compose(&self.key, &["logs", "--no-log-prefix", "--since", &format!("{seconds}s"), service]).await
    }

    /// Starts the Java Geyser with a config, for comparison. It listens on the port that is returned.
    pub async fn start_java(&self, directory: &Path, config: &str) -> Result<SocketAddr> {
        std::fs::create_dir_all(directory)?;
        std::fs::write(directory.join("config.yml"), config)?;
        let port = free_port()?;
        let variables = [
            ("GEYSERITE_NETWORK_JAVA_PORT", port.to_string()),
            ("GEYSERITE_NETWORK_JAVA", directory.canonicalize()?.display().to_string()),
        ];
        std::fs::copy(&self.key, directory.join("key.pem"))?;
        compose_with(&self.key, &["up", "-d", "--force-recreate", "java"], &variables).await?;
        let deadline = Instant::now() + PATIENCE;
        while !self.log("java", 120).await?.contains("/geyser help") {
            ensure!(Instant::now() < deadline, "the Java Geyser does not run:\n{}", self.log("java", 120).await?);
            sleep(Duration::from_millis(500)).await;
        }
        Ok(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
    }
}

async fn until_ready(key: &Path, front: Front) -> Result<()> {
    let deadline = Instant::now() + PATIENCE;
    let id = compose(key, &["ps", "-q", front.service()]).await?;
    loop {
        // What it logged before the last start does not count
        let started = docker(&["inspect", "-f", "{{.State.StartedAt}}", id.trim()]).await?;
        if front.is_ready(&docker(&["logs", "--since", started.trim(), id.trim()]).await?) {
            return Ok(());
        }
        ensure!(Instant::now() < deadline, "{front:?} is not ready after {PATIENCE:?}");
        sleep(Duration::from_millis(250)).await;
    }
}

/// Builds `e2e/network/messages` with the API of the servers, and gives it to them.
async fn install_plugin(key: &Path, directory: &Path) -> Result<()> {
    let sources = repository().join("e2e/network/messages");
    let build = directory.join("messages");
    let classes = build.join("classes");
    let _ = std::fs::remove_dir_all(&build);
    std::fs::create_dir_all(&classes)?;
    let libraries = build.join("libraries");
    let collect = "mkdir -p /tmp/api && find /data/libraries -name '*.jar' -exec cp {} /tmp/api ';'";
    compose(key, &["exec", "-T", "one", "sh", "-c", collect]).await?;
    compose(key, &["cp", "one:/tmp/api", &libraries.display().to_string()]).await?;
    let tool = |name: &str| match std::env::var_os("JAVA_HOME") {
        Some(home) => Command::new(Path::new(&home).join("bin").join(name)),
        None => Command::new(name),
    };
    // The version of Java that the servers run with
    let mut compiler = tool("javac");
    compiler.args(["--release", "25", "-proc:none", "-cp"]).arg(libraries.join("*")).arg("-d").arg(&classes);
    run(compiler.arg(sources.join("Messages.java"))).await.context("a JDK 25 or newer has to be there")?;
    std::fs::copy(sources.join("plugin.yml"), classes.join("plugin.yml"))?;
    let jar = build.join("messages.jar");
    run(tool("jar").arg("cf").arg(&jar).arg("-C").arg(&classes).arg(".")).await?;
    for server in ["one", "two"] {
        compose(key, &["cp", &jar.display().to_string(), &format!("{server}:/data/plugins/")]).await?;
    }
    Ok(std::fs::remove_dir_all(&build)?)
}

async fn compose(key: &Path, arguments: &[&str]) -> Result<String> {
    compose_with(key, arguments, &[]).await
}

async fn compose_with(key: &Path, arguments: &[&str], variables: &[(&str, String)]) -> Result<String> {
    let file = repository().join("e2e/network/docker-compose.yml");
    let mut command = Command::new("docker");
    command.args(["compose", "-f"]).arg(file).args(arguments).env("GEYSERITE_NETWORK_KEY", key);
    run(command.envs(variables.iter().map(|(name, value)| (name, value)))).await
}

async fn docker(arguments: &[&str]) -> Result<String> {
    run(Command::new("docker").args(arguments)).await
}

/// Runs a command and returns everything it says.
async fn run(command: &mut Command) -> Result<String> {
    let output = command.output().await.with_context(|| format!("{:?} can not be started", command.as_std().get_program()))?;
    let said = [output.stdout, output.stderr].map(|it| String::from_utf8_lossy(&it).into_owned()).concat();
    ensure!(output.status.success(), "{:?}: {}", command.as_std(), said.trim());
    Ok(said)
}

/// Forwards the packets of clients to a server like a UDP load balancer, and tells it the address of
/// each client with a PROXY protocol header in front of the first one.
pub struct Relay {
    pub address: SocketAddr,
    task: JoinHandle<()>,
}

/// Addresses for documentation, so they belong to nobody
pub const CLIENTS: [u8; 3] = [203, 0, 113];

impl Relay {
    pub async fn start(server: SocketAddr) -> Result<Self> {
        let front = Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?);
        let address = front.local_addr()?;
        let task = tokio::spawn(async move {
            let mut clients = HashMap::<SocketAddr, Arc<UdpSocket>>::new();
            let mut answers = JoinSet::new();
            let mut datagram = [0; 2048];
            while let Ok((length, client)) = front.recv_from(&mut datagram).await {
                let mut sent = Vec::new();
                if !clients.contains_key(&client) {
                    let Ok(back) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await else { continue };
                    if back.connect(server).await.is_err() {
                        continue;
                    }
                    let number = u8::try_from(clients.len() % 250 + 1).expect("at most 250");
                    let [a, b, c] = CLIENTS;
                    let source = SocketAddrV4::new(Ipv4Addr::new(a, b, c, number), client.port());
                    sent = proxy_protocol_header(source.into(), server);
                    let back = Arc::new(back);
                    answers.spawn(answer(back.clone(), front.clone(), client));
                    clients.insert(client, back);
                }
                sent.extend(&datagram[..length]);
                // Datagrams may get lost
                let _ = clients[&client].send(&sent).await;
            }
        });
        Ok(Self { address, task })
    }
}

async fn answer(back: Arc<UdpSocket>, front: Arc<UdpSocket>, client: SocketAddr) {
    let mut datagram = [0; 2048];
    loop {
        // Nobody listens for a moment while the server restarts
        if let Ok(length) = back.recv(&mut datagram).await {
            let _ = front.send_to(&datagram[..length], client).await;
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.task.abort();
    }
}
