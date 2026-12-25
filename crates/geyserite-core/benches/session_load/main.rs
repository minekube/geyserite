//! Measures what a player costs, without a real client.
//!
//! `cargo bench -p geyserite-core --bench session_load -- [--sessions 10] [--mobs 120] [--seconds 10]`
//!
//! It starts the real Geyser and connects RakNet clients that run in a second process, so that
//! what they need isn't counted. The packets of the Java server go through `JavaPacketHandler`,
//! the ones of the clients through the socket. Only the login is left out.

mod heap;
mod peer;
mod traffic;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::packet::{PlayerAuthInputPacket, VersionedPacket};
use bytes::Bytes;
use geyserite_core::config::GeyserConfig;
use geyserite_core::network::java_handler::JavaPacketHandler;
use geyserite_core::network::{DownstreamSession, PacketHandler, DEFAULT_BEDROCK_PROTOCOL};
use geyserite_core::session::GeyserSession;
use geyserite_core::Geyser;
use geyserite_protocol_java::packet::RawPacket;
use tokio::time::MissedTickBehavior;

use peer::Peers;

#[global_allocator]
static HEAP: heap::CountingAllocator = heap::CountingAllocator;

const TICK: Duration = Duration::from_millis(50);
/// 17 x 17 chunks, as with a view distance of 8
const VIEW_DISTANCE: i32 = 8;

struct Options {
    sessions: usize,
    mobs: i32,
    seconds: u64,
    /// Whether everyone gets in and out of boats and stands on pistons
    stress: bool,
}

impl Options {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let number = |name: &str, default: u64| {
            let value = args.iter().position(|arg| arg == name).and_then(|index| args.get(index + 1));
            value.map_or(default, |value| value.parse().expect("a number"))
        };
        Self {
            sessions: number("--sessions", 10) as usize,
            mobs: number("--mobs", 120) as i32,
            seconds: number("--seconds", 10),
            stress: args.iter().any(|arg| arg == "--stress"),
        }
    }
}

fn main() {
    if let Some(port) = peer::server_port_from_args() {
        return peer::run(port);
    }
    let options = Options::from_args();
    // Geyser creates folders where it is started
    let folder = tempfile::tempdir().expect("a temporary folder");
    std::env::set_current_dir(&folder).expect("the temporary folder exists");
    // What the logs cost counts, but not the terminal
    let log = std::fs::File::create("/dev/null").expect("/dev/null");
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).with_writer(log).init();

    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    runtime.block_on(run(options));
    std::process::exit(0);
}

async fn run(options: Options) {
    let address = SocketAddr::from(([127, 0, 0, 1], free_port()));

    let started = Instant::now();
    Geyser::init(config(address), None);
    Geyser::instance().start().await.expect("Geyser starts");
    println!("startup                         {:>10.0} ms", millis(started.elapsed()));
    settle().await;
    let idle = heap::usage();
    println!("idle: heap {}, resident {}", mib(idle.live), mib(idle.resident));

    let peers = Peers::start(address.port());
    let mut players = Vec::new();
    for _ in 0..options.sessions {
        players.push(Player::join(&peers).await);
    }
    settle().await;
    let joined = heap::usage();
    println!("per session, before the world   {:>10.0} KiB heap", joined.per_session(&idle, &options));

    costs(&players[0], &options);
    input_cost(&players[0]).await;
    // The first player already has the world from the measurements
    for player in &players {
        for packet in traffic::join(VIEW_DISTANCE, options.mobs) {
            player.java.handle_packet(&packet);
            tokio::task::yield_now().await;
        }
    }
    settle().await;
    let in_world = heap::usage();
    println!("per session, with the world     {:>10.0} KiB heap", in_world.per_session(&idle, &options));

    play(&players, &peers, &options).await;
    settle().await;
    let end = heap::usage();
    println!("per session, after playing      {:>10.0} KiB heap", end.per_session(&idle, &options));
    println!("end: heap {}, resident {}", mib(end.live), mib(end.resident));
}

fn config(address: SocketAddr) -> GeyserConfig {
    let mut config = GeyserConfig::default();
    config.bedrock.address = address;
    config.bedrock.transport = serde_yaml::from_str("both").expect("a transport");
    config.bedrock.webrtc_port = free_port();
    config.enable_metrics = false;
    config
}

struct Player {
    session: Arc<GeyserSession>,
    java: JavaPacketHandler,
}

impl Player {
    async fn join(peers: &Peers) -> Self {
        let sessions = Geyser::instance().session_manager();
        let before: Vec<u64> = sessions.all_sessions().iter().map(|session| session.geyser_id()).collect();
        peers.connect();
        let session = loop {
            tokio::time::sleep(Duration::from_millis(5)).await;
            let new = sessions.all_sessions().into_iter().find(|it| !before.contains(&it.geyser_id()));
            if let Some(session) = new {
                break session;
            }
        };
        // An address may only have a few connections
        sessions.decrement_connection_count(session.address().ip());

        let downstream = DownstreamSession::connect(peers.java_address(), None).await.expect("a Java server");
        session.set_downstream(downstream);
        session.set_logged_in(true);
        session.set_spawned(true);
        session.upstream().write().set_protocol_version(DEFAULT_BEDROCK_PROTOCOL);
        Self { java: JavaPacketHandler::new(session.clone()), session }
    }
}

/// How long the packets take that there are many of, each on its own
fn costs(player: &Player, options: &Options) {
    let measure = |name: &str, packets: Vec<RawPacket>| {
        let before = heap::usage();
        let start = Instant::now();
        for packet in &packets {
            player.java.handle_packet(packet);
        }
        print_cost(name, start.elapsed(), heap::usage().allocations - before.allocations, packets.len());
    };
    let chunks = |kind| (0..200).map(|index| traffic::chunk(index % 17, index / 17, kind)).collect();
    // Creates everything that is only created once
    traffic::join(1, options.mobs).iter().for_each(|packet| player.java.handle_packet(packet));

    measure("chunk, surface", chunks(traffic::Terrain::Surface));
    measure("chunk, large palettes", chunks(traffic::Terrain::Mixed));
    let ticks = 0..200;
    measure("entity move", ticks.clone().flat_map(|tick| traffic::moves(tick, options.mobs)).collect());
    measure("entity metadata", ticks.clone().flat_map(|tick| traffic::metadata(tick, options.mobs)).collect());
    measure("block update", ticks.clone().flat_map(traffic::block_updates).collect());
    measure("section update, 64 blocks", ticks.clone().map(traffic::section_update).collect());
    measure("sidebar score", ticks.flat_map(traffic::scores).collect());
}

/// How long the packet takes that every client sends 20 times a second, with all the collisions
async fn input_cost(player: &Player) {
    const INPUTS: u64 = 5000;
    let inputs: Vec<Bytes> = (0..INPUTS).map(peer::player_input_body).collect();
    let mut handler = PacketHandler::new(player.session.clone());
    let before = heap::usage();
    let start = Instant::now();
    for input in inputs {
        handler.handle_packet_raw(PlayerAuthInputPacket::packet_id(), input).await;
    }
    print_cost("player input", start.elapsed(), heap::usage().allocations - before.allocations, INPUTS as usize);
}

fn print_cost(name: &str, time: Duration, allocations: u64, count: usize) {
    println!(
        "{name:<32}{:>10.2} us {:>8.1} allocations",
        time.as_secs_f64() * 1e6 / count as f64,
        allocations as f64 / count as f64,
    );
}

/// Lets everyone play for a while and measures the whole process
async fn play(players: &[Player], peers: &Peers, options: &Options) {
    peers.play();
    // The backlog of the join is not part of it
    tokio::time::sleep(Duration::from_secs(2)).await;

    let before = heap::usage();
    let start = Instant::now();
    let tasks: Vec<_> = players
        .iter()
        .map(|player| {
            let java = JavaPacketHandler::new(player.session.clone());
            let (mobs, ticks) = (options.mobs, options.seconds as i32 * 20);
            let stressed = options.stress.then(|| player.session.player_entity().entity_id());
            tokio::spawn(async move {
                let mut slowest = Duration::ZERO;
                let mut interval = tokio::time::interval(TICK);
                interval.set_missed_tick_behavior(MissedTickBehavior::Burst);
                for tick in 0..ticks {
                    let due = interval.tick().await;
                    let stress = stressed.map(|player| traffic::stress(tick, player)).unwrap_or_default();
                    for packet in traffic::tick(tick, mobs).into_iter().chain(stress) {
                        java.handle_packet(&packet);
                        tokio::task::yield_now().await;
                    }
                    slowest = slowest.max(due.elapsed());
                }
                slowest
            })
        })
        .collect();
    let mut slowest = Duration::ZERO;
    for task in tasks {
        slowest = slowest.max(task.await.expect("the session goes on"));
    }
    let time = start.elapsed().as_secs_f64();
    let after = heap::usage();
    let cpu = (after.cpu - before.cpu).as_secs_f64();
    println!(
        "playing: {:.2} % of a core per player, slowest tick {:.1} ms, {:.0} allocations per player and tick",
        cpu / time / players.len() as f64 * 100.0,
        millis(slowest),
        (after.allocations - before.allocations) as f64 / (time * 20.0) / players.len() as f64,
    );
    let ticks: Vec<u64> = players.iter().map(|player| player.session.ticks()).collect();
    println!("session ticks: {ticks:?}, open sessions: {}", players.iter().filter(|it| !it.session.is_closed()).count());
}

/// Waits until what was queued is sent
async fn settle() {
    tokio::time::sleep(Duration::from_secs(1)).await;
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn mib(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

impl heap::Usage {
    fn per_session(&self, idle: &Self, options: &Options) -> f64 {
        (self.live as f64 - idle.live as f64) / 1024.0 / options.sessions as f64
    }
}

fn free_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").and_then(|it| it.local_addr()).expect("a port").port()
}
