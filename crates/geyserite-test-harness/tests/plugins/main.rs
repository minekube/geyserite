//! Bedrock clients join real servers that have Geyserite as a plugin: Paper, Folia, Velocity and Fabric, with
//! Floodgate and without. `e2e/README.md` says how to run it.
//!
//! Each server runs here and not in a container, as the plugin and its program depend on the system.

#![expect(clippy::large_futures, clippy::print_stdout, reason = "it is a test")]

mod server;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::TextPacket;
use futures::StreamExt;
use geyserite_test_harness::client::{Client, Keeps, Moment, Options, Player, Transport, NEWEST, PATIENCE};
use geyserite_test_harness::process::free_port;
use rak_rs::protocol::SESSION_TIMEOUT;

use server::{Files, JavaServer, Setup, Software};

const LONGEST: Duration = Duration::from_secs(240);

const SETUPS: [Setup; 7] = [
    Setup { name: "paper", software: Software::Paper, floodgate: false },
    Setup { name: "paper-floodgate", software: Software::Paper, floodgate: true },
    Setup { name: "folia", software: Software::Folia, floodgate: false },
    Setup { name: "velocity", software: Software::Velocity, floodgate: false },
    Setup { name: "velocity-floodgate", software: Software::Velocity, floodgate: true },
    Setup { name: "fabric", software: Software::Fabric, floodgate: false },
    Setup { name: "fabric-floodgate", software: Software::Fabric, floodgate: true },
];

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let chosen: Vec<_> =
        SETUPS.iter().filter(|it| names.is_empty() || names.iter().any(|name| it.name == name)).collect();
    ensure!(!chosen.is_empty(), "there are only {}", SETUPS.map(|it| it.name).join(", "));
    let files = Files::from_environment()?;
    let at_once = std::env::var("GEYSERITE_PLUGINS_AT_ONCE").map_or(Ok(3), |it| it.parse())?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("plugins");
    let own_address = own_address()?;
    let results: Vec<bool> = futures::stream::iter(chosen)
        .map(|setup| async {
            let begun = Instant::now();
            let directory = directory.join(setup.name);
            let result = tokio::time::timeout(LONGEST, check(setup, &files, &directory, own_address))
                .await
                .unwrap_or_else(|_| Err(anyhow::anyhow!("not done after {LONGEST:?}")));
            let seconds = begun.elapsed().as_secs_f32();
            match &result {
                Ok(()) => println!("ok      {} ({seconds:.1} s)", setup.name),
                Err(error) => println!(
                    "FAILED  {} ({seconds:.1} s)\n          {error:#}\n          The logs are in {}",
                    setup.name,
                    directory.display()
                ),
            }
            result.is_ok()
        })
        .buffer_unordered(at_once)
        .collect()
        .await;
    Ok(if results.iter().all(|it| *it) { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The whole life of a server with the plugin
async fn check(setup: &Setup, files: &Files, directory: &Path, own_address: Ipv4Addr) -> Result<()> {
    if directory.exists() {
        std::fs::remove_dir_all(directory)?;
    }
    let bedrock = free_port()?;
    let backend = match setup.software {
        Software::Velocity => Some(JavaServer::start_backend(files, &directory.join("backend")).await?),
        _ => None,
    };
    let backend_port = backend.as_ref().map(|it| it.port);
    let main = JavaServer::start(setup, files, &directory.join("server"), bedrock, backend_port).await?;
    let mut stage = Stage { setup, main, backend, bedrock, own_address };

    let joins = "Bedrock players can join on port";
    stage.main.until(0, &format!("{joins} {bedrock}")).await?;
    ensure!(
        stage.main.log(0).iter().any(|it| it.contains("Took over from Geyser")) == setup.has_config_of_geyser(),
        "the config of Geyser"
    );
    stage.join(Transport::NetherNet).await?.leave().await;
    let steve = stage.join(Transport::RakNet).await?;
    stage.commands(&steve).await?;

    // It comes back after a crash, and so can the players
    let seen = stage.main.log(0).len();
    kill(stage.child().await?).await?;
    stage.main.until(seen, "It starts again in 1 seconds").await?;
    // A killed server says nothing, so the client only knows it after the timeout of RakNet
    let patience = SESSION_TIMEOUT + PATIENCE;
    steve.until_within(patience, "they are gone", |state| state.ended.is_some()).await?;
    stage.main.until(seen, joins).await?;
    let steve = stage.join(Transport::RakNet).await?;

    let seen = stage.main.log(0).len();
    stage.main.run("geyserite restart").await?;
    steve.until("they have to leave", |state| state.ended.is_some()).await?;
    stage.main.until(seen, joins).await?;
    stage.join(Transport::RakNet).await?.leave().await;

    // Floodgate itself lets nobody in anymore after this: its threads have ended, but not what uses them
    if setup.software == Software::Paper && !setup.floodgate {
        let seen = stage.main.log(0).len();
        stage.main.run("bukkit:reload confirm").await?;
        stage.main.until(seen, "Geyser shutdown successfully").await?;
        stage.main.until(seen, joins).await?;
    }
    let steve = stage.join(Transport::NetherNet).await?;

    // Nothing may be left of it, however the server ends
    let child = stage.child().await?;
    if setup.floodgate {
        stage.main.kill().await?;
    } else {
        let seen = stage.main.log(0).len();
        stage.main.stop().await?;
        stage.main.until(seen, "Geyser shutdown successfully").await?;
    }
    steve.until_within(patience, "the server is gone", |state| state.ended.is_some()).await?;
    let deadline = Instant::now() + Duration::from_secs(20);
    while UdpSocket::bind((Ipv4Addr::UNSPECIFIED, bedrock)).is_err() {
        ensure!(Instant::now() < deadline, "process {child} still has the port 20 s after the server has ended");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    if let Some(backend) = &mut stage.backend {
        backend.stop().await?;
    }
    stage.has_no_errors()
}

/// How many logins in a row Floodgate can lose, which happens twice on a slow machine. A login that is wrong fails
/// each time.
const MOST_LOST_LOGINS: usize = 3;

struct Stage<'a> {
    setup: &'a Setup,
    main: JavaServer,
    /// Behind Velocity
    backend: Option<JavaServer>,
    /// The port where Bedrock players join
    bedrock: u16,
    own_address: Ipv4Addr,
}

impl Stage<'_> {
    /// The name that Steve has on the server
    fn steve(&self) -> &'static str {
        if self.setup.floodgate {
            ".Steve"
        } else {
            "Steve"
        }
    }

    /// Joins, and the server has to know who it is and from where.
    async fn join(&self, transport: Transport) -> Result<Client> {
        let world = self.backend.as_ref().unwrap_or(&self.main);
        let seen = world.log(0).len();
        // A client that connects to its own machine has the address that it connects to. The one that is not the loopback
        // address shows whether the server really knows it. NetherNet can't use that with a VPN or a firewall.
        let own: IpAddr = match transport {
            Transport::RakNet => self.own_address.into(),
            Transport::NetherNet => Ipv4Addr::LOCALHOST.into(),
        };
        let options = Options {
            server: (own, self.bedrock).into(),
            transport,
            version: NEWEST,
            keeps: Keeps::AllButChunks,
            keeps_blocks: false,
            downloads_packs: false,
            is_original: false,
            answers_at_once: false,
        };
        let mut steve = Client::join(Player::new("Steve"), &options).await;
        for _ in 0..MOST_LOST_LOGINS {
            if steve.is_ok() || !self.floodgate_lost_the_login() {
                break;
            }
            println!("        Floodgate on Velocity lost a login, Steve joins again");
            steve = Client::join(Player::new("Steve"), &options).await;
        }
        let steve = steve.with_context(|| self.last_lines())?;
        let line = world.until(seen, "logged in with entity id").await?;
        // Without Floodgate, nobody tells the server the address of the player
        let address = if self.setup.floodgate { own } else { Ipv4Addr::LOCALHOST.into() };
        let start = format!("{}[/{address}", self.steve());
        ensure!(line.contains(&start), "the server should know them as {start}: {line}");
        Ok(steve)
    }

    /// Floodgate closes the connection to a Velocity that is still new now and then, whoever connects. `tests/network`
    /// knows why. Then the log has the player from Floodgate, but not from Velocity.
    fn floodgate_lost_the_login(&self) -> bool {
        let log = self.main.log(0);
        let last = log
            .iter()
            .rfind(|it| it.contains("Floodgate player who is logged in as") || it.contains("[connected player]"));
        self.setup.software == Software::Velocity && last.is_some_and(|it| it.contains("Floodgate player who"))
    }

    /// The command, from the console and from players
    async fn commands(&self, steve: &Client) -> Result<()> {
        let seen = self.main.log(0).len();
        self.main.run("geyserite list").await?;
        let list = self.main.until(seen, "Online Players (1): ").await?;
        ensure!(list.contains("Steve"), "{list}");

        let says = |moment: Moment, part: &'static str| async move {
            steve.packet::<TextPacket>(moment, part, |it| format!("{it:?}").contains(part)).await.map(drop)
        };
        let moment = steve.now();
        // Nobody else may stop it. The server answers in order, so what comes next says that there was no answer
        steve.run("/geyserite status").await?;
        steve.run("/nothing-like-this").await?;
        says(moment, "nothing-like-this").await?;
        let texts = format!("{:?}", steve.packets::<TextPacket>(moment));
        ensure!(!texts.contains("has been running"), "everybody can use it: {texts}");
        if self.setup.software == Software::Velocity {
            // It has no operators, only plugins for permissions
            return Ok(());
        }
        self.main.run(&format!("op {}", self.steve())).await?;
        self.main.until(seen, "server operator").await?;
        steve.run("/geyserite status").await?;
        says(moment, "has been running").await?;
        steve.run("/geyserite list").await?;
        says(moment, "Online Players (1): ").await
    }

    /// The process of Geyserite
    async fn child(&self) -> Result<u32> {
        let seen = self.main.log(0).len();
        self.main.run("geyserite").await?;
        let status = self.main.until(seen, " as process ").await?;
        let (_, id) = status.split_once(" as process ").context("a process")?;
        id.chars().take_while(char::is_ascii_digit).collect::<String>().parse().context(status)
    }

    fn has_no_errors(&self) -> Result<()> {
        let errors: Vec<_> = self
            .main
            .log(0)
            .into_iter()
            .filter(|it| it.contains("com.minekube.geyserite") || (it.contains("ERROR") && it.contains("eyserite")))
            // The clients have no Microsoft account, and it warns about that
            .filter(|it| {
                !["XBOX AUTH", "While this allows using Bedrock", "validate-bedrock-login"]
                    .iter()
                    .any(|part| it.contains(part))
            })
            .collect();
        ensure!(errors.is_empty(), "there are errors:\n{}", errors.join("\n"));
        Ok(())
    }

    fn last_lines(&self) -> String {
        let log = self.main.log(0);
        log[log.len().saturating_sub(15)..].join("\n")
    }
}

/// An address of this machine other than the one everybody has. Nothing is sent to anybody else to find it.
fn own_address() -> Result<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    let found = match std::env::var("GEYSERITE_PLUGINS_ADDRESS") {
        Ok(address) => address.parse()?,
        Err(_) => match socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).and_then(|()| socket.local_addr()) {
            Ok(SocketAddr::V4(address)) => *address.ip(),
            _ => Ipv4Addr::LOCALHOST,
        },
    };
    // Some VPNs don't let a machine talk to itself
    let receiver = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    receiver.set_read_timeout(Some(Duration::from_secs(1)))?;
    let sent = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?.send_to(&[1], (found, receiver.local_addr()?.port()));
    if sent.is_err() || receiver.recv(&mut [0]).is_err() {
        println!("This machine can't reach itself at its own address, so the address of the players proves nothing.");
        println!("Set GEYSERITE_PLUGINS_ADDRESS to another one of it.");
        return Ok(Ipv4Addr::LOCALHOST);
    }
    Ok(found)
}

/// Ends a process that has no time for anything anymore.
async fn kill(process: u32) -> Result<()> {
    let id = process.to_string();
    let mut command = if cfg!(windows) {
        let mut command = tokio::process::Command::new("taskkill");
        command.args(["/F", "/PID", &id]);
        command
    } else {
        let mut command = tokio::process::Command::new("kill");
        command.args(["-9", &id]);
        command
    };
    ensure!(command.output().await?.status.success(), "process {id} can not be killed");
    Ok(())
}

/// Copies a directory without taking more space. Nobody writes into these files, servers only replace them.
fn link_all(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target: PathBuf = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            link_all(&entry.path(), &target)?;
        } else if std::fs::hard_link(entry.path(), &target).is_err() {
            // On another disk
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
