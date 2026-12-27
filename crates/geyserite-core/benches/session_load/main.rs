//! Measures what a player costs, without a real client.
//!
//! `cargo bench -p geyserite-core --bench session_load -- [--sessions 10] [--mobs 120] [--recipes 300] [--own-recipes] [--seconds 10] [--apart | --groups] [--view 8] [--allocations] [--profile] [--owners] [--chunks folder]`
//!
//! It starts the real Geyser and connects RakNet clients that run in a second process, so that
//! what they need isn't counted. The packets of the Java server go through `JavaPacketHandler`,
//! the ones of the clients through a socket, compressed and encrypted. The sessions are created here,
//! because only the check of who the player is is left out.
//!
//! `--chunks` takes the overworld of a real server, the folder with its `.mca` files. The benchmark itself keeps
//! these chunks too, so they count to what is there before the first player.
//!
//! The memory of this process says nothing about the real one, so only the heap is shown.

#![expect(clippy::exit, clippy::print_stderr, clippy::print_stdout, clippy::unwrap_used, reason = "it is a benchmark")]

mod heap;
mod log;
mod login;
mod peer;
mod profiling;
#[path = "../../src/test_time.rs"]
mod test_time;
mod traffic;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::{Connection, Listener, ListenerConfig, RakNetConfig};
use bedrock_protocol_rs::packet::{PlayerAuthInputPacket, VersionedPacket};
use bytes::Bytes;
use geyserite_core::config::GeyserConfig;
use geyserite_core::network::downstream::DownstreamReader;
use geyserite_core::network::java_handler::JavaPacketHandler;
use geyserite_core::network::{DownstreamSession, PacketHandler, DEFAULT_BEDROCK_PROTOCOL};
use geyserite_core::session::GeyserSession;
use geyserite_core::Geyser;
use geyserite_protocol_java::packet::RawPacket;
use tokio::time::MissedTickBehavior;

use peer::{Peers, Place};

/// Where nobody else is
const MEASUREMENTS: Place = Place(-100);

#[global_allocator]
static HEAP: heap::CountingAllocator = heap::CountingAllocator;

/// How many KiB of a player may stay when they were here before
const MAX_KEPT: f64 = 2.0;
const TICK: Duration = Duration::from_millis(50);

struct Options {
    sessions: usize,
    mobs: i32,
    /// How many recipes the players know
    recipes: i32,
    /// Whether everybody knows other ones
    own_recipes: bool,
    seconds: u64,
    /// Whether everyone gets in and out of boats and stands on pistons
    stress: bool,
    /// Whether everyone is somewhere else, so that no two players see the same chunk
    apart: bool,
    /// Whether 1 to 10 players at a time are in the same world and the others in another one, as on a
    /// proxy for many servers
    groups: bool,
    /// Whether to show what allocates while everyone plays
    allocations: bool,
    /// Whether to show what the processor does while everyone plays
    profile: bool,
    /// Whether to show who has the memory of the players at the end
    owners: bool,
    /// How many chunks the players see in every direction
    view_distance: i32,
    /// A folder with the region files of a real world
    chunks: Option<PathBuf>,
}

impl Options {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let value = |name: &str| args.iter().position(|arg| arg == name).and_then(|index| args.get(index + 1));
        let number = |name: &str, default: u64| value(name).map_or(default, |value| value.parse().expect("a number"));
        Self {
            sessions: number("--sessions", 10) as usize,
            mobs: number("--mobs", 120) as i32,
            recipes: number("--recipes", 300) as i32,
            own_recipes: args.iter().any(|arg| arg == "--own-recipes"),
            seconds: number("--seconds", 10),
            stress: args.iter().any(|arg| arg == "--stress"),
            apart: args.iter().any(|arg| arg == "--apart"),
            groups: args.iter().any(|arg| arg == "--groups"),
            allocations: args.iter().any(|arg| arg == "--allocations"),
            owners: args.iter().any(|arg| arg == "--owners"),
            view_distance: number("--view", 8) as i32,
            profile: args.iter().any(|arg| arg == "--profile"),
            chunks: value("--chunks").map(PathBuf::from),
        }
    }

    /// Players in different places see different chunks
    fn place(&self, player: usize) -> Place {
        let place = if self.apart {
            player
        } else if self.groups {
            // Groups of 1, 2, 3 and up to 10 players, then again
            let mut group = 0;
            let mut others = player;
            while others > group % 10 {
                others -= group % 10 + 1;
                group += 1;
            }
            group
        } else {
            0
        };
        Place(place as i32 * 100)
    }
}

fn main() {
    if let Some(port) = peer::server_port_from_args() {
        return peer::run(port);
    }
    let options = Options::from_args();
    if let Some(folder) = &options.chunks {
        println!("{} real chunks", traffic::real::load(folder).expect("chunks of a world"));
    }
    // Geyser creates folders where it is started
    let folder = tempfile::tempdir().expect("a temporary folder");
    std::env::set_current_dir(&folder).expect("the temporary folder exists");
    login::save_skins(folder.path());
    // What the logs cost counts, but not the terminal
    let log = std::sync::Mutex::new(log::Log::create());
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).with_ansi(false).with_writer(log).init();

    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    runtime.block_on(run(options));
    std::process::exit(0);
}

async fn run(options: Options) {
    let started = Instant::now();
    Geyser::init(config(), None);
    Geyser::instance().start().await.expect("Geyser starts");
    println!("startup                         {:>10.0} ms", millis(started.elapsed()));
    settle(options.sessions).await;
    println!("idle: {}", heap::usage());

    let mut listener = listen().await;
    let peers = Peers::start(listener.address().port());
    // Also creates what stays from the first player on
    let first = Player::connect(&mut listener, &peers, options.sessions, MEASUREMENTS, &options).await;
    costs(&first, &options).await;
    input_cost(&first).await;
    all_leave(vec![first], &options).await;
    let nobody = heap::usage();
    println!("once a player was there: {nobody}");

    // The second player of a server needs less than the first one
    let one = Player::connect(&mut listener, &peers, options.sessions + 1, MEASUREMENTS, &options).await;
    settle(options.sessions).await;
    let with_one = heap::usage();
    let two = Player::connect(&mut listener, &peers, options.sessions + 3, MEASUREMENTS, &options).await;
    settle(options.sessions).await;
    let with_two = heap::usage();
    let shared = (with_one.live * 2).saturating_sub(nobody.live + with_two.live);
    println!("shared by all of a server      {:>10} KiB heap, only once", shared / 1024);
    all_leave(vec![one, two], &options).await;
    let mut idle = heap::usage();
    idle.live += shared;
    heap::OWNERS.store(options.owners, Ordering::Relaxed);

    let start = heap::usage();
    let mut players = Vec::new();
    for index in 0..options.sessions {
        players.push(Player::connect(&mut listener, &peers, index, options.place(index), &options).await);
    }
    println!(
        "join                            {:>10.0} ms of a core per player",
        millis(heap::usage().cpu.saturating_sub(start.cpu)) / options.sessions as f64
    );
    settle(options.sessions).await;
    let joined = heap::usage();
    println!("per session, before the world   {:>10.0} KiB heap", joined.per_session(&idle, &options));

    let start = heap::usage();
    let mut world = (MEASUREMENTS, Vec::new());
    let mut generating = Duration::ZERO;
    for player in &players {
        if world.0 != player.place {
            let start = heap::usage();
            world = (player.place, traffic::join(player.place, options.view_distance, options.mobs));
            generating += heap::usage().cpu.saturating_sub(start.cpu);
        }
        world.1.iter().for_each(|packet| player.receive(packet.clone()));
        player.session.wait_for_event_loop().await;
    }
    drop(world);
    let loading = heap::usage().cpu.saturating_sub(start.cpu + generating);
    let chunks = (options.view_distance * 2 + 1).pow(2) as usize;
    for player in &players {
        assert_eq!(player.session.chunk_cache().read().len(), chunks, "a chunk was sent but isn't there");
    }
    log::assert_no_problems();
    println!(
        "loading the world               {:>10.0} ms of a core per player",
        millis(loading) / players.len() as f64
    );
    settle(options.sessions).await;
    let in_world = heap::usage();
    println!("per session, with the world     {:>10.0} KiB heap", in_world.per_session(&idle, &options));
    println!("{} with the world: {in_world}", options.sessions);

    play(&players, &peers, &options).await;
    settle(options.sessions).await;
    let end = heap::usage();
    println!("per session, after playing      {:>10.0} KiB heap", end.per_session(&idle, &options));
    println!("end: {end}");

    for player in &players {
        player.session.chunk_cache().write().clear();
    }
    let without = heap::usage();
    if options.owners {
        heap::print_owners();
    }
    log::assert_no_problems();
    println!("the chunks of each session      {:>10.0} KiB heap", end.per_session(&without, &options));
    println!("the rest of each session        {:>10.0} KiB heap", without.per_session(&idle, &options));

    // Some things stay for a while, like the skins, but the same players must not add more
    let last = all_leave(players, &options).await;
    println!("the last session was gone after {:>8.1} s", last.as_secs_f64());
    let left = heap::usage();
    println!("after everyone left: {left}, {:.1} KiB more for each session", left.per_session(&nobody, &options));
    let mut players = Vec::new();
    for index in 0..options.sessions {
        players.push(Player::connect(&mut listener, &peers, index, options.place(index), &options).await);
    }
    all_leave(players, &options).await;
    let left_again = heap::usage();
    let kept = left_again.per_session(&left, &options);
    println!("after they left again: {left_again}, {kept:.1} KiB more for each session");
    assert!(kept < MAX_KEPT, "something of the players is never freed");
}

/// Waits until nothing of the players is there anymore. Returns how long their sessions stayed.
async fn all_leave(players: Vec<Player>, options: &Options) -> Duration {
    let sessions: Vec<_> = players.iter().map(|player| Arc::downgrade(&player.session)).collect();
    for player in players {
        player.leave().await;
    }
    let living = || sessions.iter().filter(|session| session.strong_count() > 0).count();
    let start = Instant::now();
    let mut next_report = Duration::from_secs(20);
    while living() > 0 {
        if start.elapsed() > next_report {
            // On a busy machine it may take longer until the client has everything
            for session in sessions.iter().filter_map(Weak::upgrade) {
                let upstream = session.upstream().read();
                let connection = upstream.connection();
                println!(
                    "a session is still there after {:.0} s: {} references, connection closed: {}, unsent: {} bytes",
                    start.elapsed().as_secs_f64(),
                    Arc::strong_count(&session) - 1,
                    connection.is_closed(),
                    connection.unsent_bytes(),
                );
            }
            next_report += Duration::from_secs(10);
        }
        assert!(start.elapsed() < Duration::from_secs(90), "{} sessions stay after their players left", living());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let stayed = start.elapsed();
    settle(options.sessions).await;
    stayed
}

/// The server has its own listener, but only sessions that logged in can be found there
async fn listen() -> Listener {
    let config = RakNetConfig {
        transport: ListenerConfig { max_mtu: 1400, ..Default::default() },
        broadcast_port: 0,
        status: Box::new(|_| unreachable!("the clients know the server")),
        is_proxy: Box::new(|_| true),
        accepts: Box::new(|_, _| true),
    };
    Listener::bind(SocketAddr::from(([127, 0, 0, 1], free_port())), config).await.expect("a listener")
}

fn config() -> GeyserConfig {
    let mut config = GeyserConfig::default();
    config.bedrock.address = "127.0.0.1".into();
    config.bedrock.port = free_port();
    config.enable_metrics = false;
    config.bedrock.signaling.stun_discovery = false;
    config
}

#[derive(Clone)]
struct Player {
    session: Arc<GeyserSession>,
    java: Arc<JavaPacketHandler>,
    place: Place,
    /// Nobody reads from it, but every session has one
    _reader: Arc<DownstreamReader>,
}

impl Player {
    async fn connect(listener: &mut Listener, peers: &Peers, index: usize, place: Place, options: &Options) -> Self {
        peers.connect(place);
        let connection = listener.accept().await.expect("the client connects");
        peer::secure(&connection);
        Self::join(connection, peers, index, place, options).await
    }

    /// Everything from the first packet until the client may load the world
    async fn join(connection: Connection, peers: &Peers, index: usize, place: Place, options: &Options) -> Self {
        let geyser = Geyser::instance();
        let translators = geyser.inventory_translator_registry().clone();
        let session = Arc::new(GeyserSession::new(connection, DEFAULT_BEDROCK_PROTOCOL, translators));
        session.set_self_ref(&session);
        session.start_event_loop();
        geyser.session_manager().add_pending_session(session.clone());
        tokio::spawn(receive(session.clone()));

        let (downstream, mut reader) =
            DownstreamSession::connect(peers.java_address(), None).await.expect("a Java server");
        session.set_downstream(downstream.clone());
        session.set_logged_in(true);
        login::log_in(&session, downstream, &mut reader, index).await;
        session.update_ticking_state(20.0, false);
        let player =
            Self { java: Arc::new(JavaPacketHandler::new(session.clone())), session, place, _reader: Arc::new(reader) };
        login::game(index, place, options.recipes, options.own_recipes)
            .into_iter()
            .for_each(|packet| player.receive(packet));
        player.session.wait_for_event_loop().await;
        assert!(player.session.is_spawned(), "the player is not in the world");
        player
    }

    async fn leave(self) {
        self.session.disconnect("The end");
        self.session.wait_for_event_loop().await;
    }

    /// A packet of the Java server, which waits for its turn
    fn receive(&self, packet: RawPacket) {
        let java = self.java.clone();
        self.session.execute_in_event_loop(move |_| java.handle_packet(packet));
    }
}

async fn receive(session: Arc<GeyserSession>) {
    let connection = session.upstream().read().connection();
    let mut handler = PacketHandler::new(session);
    while let Ok(packets) = connection.recv().await {
        for (id, data) in packets {
            handler.handle_packet_raw(id, data);
        }
    }
}

/// How long the packets take that there are many of, each on its own
async fn costs(player: &Player, options: &Options) {
    let measure = |name: &'static str, packets: Vec<RawPacket>| {
        let java = player.java.clone();
        // As one task, so that nothing else of the session is measured
        player.session.execute_in_event_loop(move |_| {
            let rounds = (0..3).map(|_| {
                let before = heap::usage();
                let start = test_time::thread_time();
                packets.iter().for_each(|packet| java.handle_packet(packet.clone()));
                (test_time::thread_time().saturating_sub(start), heap::usage().allocations - before.allocations)
            });
            let (time, allocations) = rounds.min().expect("three rounds");
            print_cost(name, time, allocations, packets.len());
        });
        player.session.wait_for_event_loop()
    };
    let chunks = |kind| (0..200).map(|index| traffic::chunk(MEASUREMENTS.0 + index % 17, index / 17, kind)).collect();
    // Creates everything that is only created once
    traffic::join(player.place, 1, options.mobs).into_iter().for_each(|packet| player.receive(packet));
    player.session.wait_for_event_loop().await;

    measure("chunk, surface", chunks(traffic::Terrain::Surface)).await;
    measure("chunk, large palettes", chunks(traffic::Terrain::Mixed)).await;
    let ticks = 0..200;
    measure("entity move", ticks.clone().flat_map(|tick| traffic::moves(tick, options.mobs)).collect()).await;
    measure("entity metadata", ticks.clone().flat_map(|tick| traffic::metadata(tick, options.mobs)).collect()).await;
    measure("block update", ticks.clone().flat_map(|tick| traffic::block_updates(MEASUREMENTS, tick)).collect()).await;
    measure(
        "section update, 64 blocks",
        ticks.clone().map(|tick| traffic::section_update(MEASUREMENTS, tick)).collect(),
    )
    .await;
    measure("sidebar score", ticks.flat_map(traffic::scores).collect()).await;
}

/// How long the packet takes that every client sends 20 times a second, with all the collisions
async fn input_cost(player: &Player) {
    const INPUTS: u64 = 5000;
    let inputs: Vec<Bytes> = (0..INPUTS).map(|tick| peer::player_input_body(player.place, tick)).collect();
    let mut handler = PacketHandler::new(player.session.clone());
    let before = heap::usage();
    let start = Instant::now();
    for input in inputs {
        handler.handle_packet_raw(PlayerAuthInputPacket::packet_id(), input);
    }
    player.session.wait_for_event_loop().await;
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

    // The Java server isn't measured. All players in the same place get the same.
    let mut traffic = HashMap::<Place, Arc<Vec<Vec<RawPacket>>>>::new();
    for player in players {
        let ticks = 0..options.seconds as i32 * 20;
        traffic
            .entry(player.place)
            .or_insert_with(|| Arc::new(ticks.map(|tick| traffic::tick(player.place, tick, options.mobs)).collect()));
    }
    if options.profile {
        let duration = Duration::from_secs(options.seconds.saturating_sub(1).max(1));
        std::thread::spawn(move || println!("{}", profiling::functions(duration).expect("a profile")));
    }

    heap::WATCHED.store(options.allocations, Ordering::Relaxed);
    let before = heap::usage();
    let start = Instant::now();
    let tasks: Vec<_> = players
        .iter()
        .map(|player| {
            let player = player.clone();
            let traffic = traffic[&player.place].clone();
            let stressed = options.stress.then(|| player.session.player_entity().entity_id());
            tokio::spawn(async move {
                // How long the packets of every tick take until all of them are translated
                let mut waits = Vec::new();
                let mut interval = tokio::time::interval(TICK);
                interval.set_missed_tick_behavior(MissedTickBehavior::Burst);
                for (tick, packets) in traffic.iter().enumerate() {
                    let due = interval.tick().await;
                    let stress = stressed.map(|id| traffic::stress(player.place, tick as i32, id)).unwrap_or_default();
                    for packet in packets.iter().cloned().chain(stress) {
                        player.receive(packet);
                    }
                    player.session.wait_for_event_loop().await;
                    waits.push(due.elapsed());
                }
                waits
            })
        })
        .collect();
    let mut waits = Vec::new();
    for task in tasks {
        waits.extend(task.await.expect("the session goes on"));
    }
    waits.sort();
    let time = start.elapsed().as_secs_f64();
    let after = heap::usage();
    heap::WATCHED.store(false, Ordering::Relaxed);
    let cpu = after.cpu.saturating_sub(before.cpu).as_secs_f64();
    println!(
        "a tick of a player takes {:.0} us of a core",
        cpu * 1e6 / options.seconds as f64 / 20.0 / players.len() as f64
    );
    println!(
        "playing: {:.2} % of a core per player, {:.0} allocations per player and tick",
        cpu / time / players.len() as f64 * 100.0,
        (after.allocations - before.allocations) as f64 / (options.seconds as f64 * 20.0) / players.len() as f64,
    );
    println!(
        "the packets of a tick take {:.1} ms (median), {:.1} ms (99 %), {:.1} ms (longest)",
        millis(waits[waits.len() / 2]),
        millis(waits[waits.len() * 99 / 100]),
        millis(waits[waits.len() - 1]),
    );
    let ticks: Vec<u64> = players.iter().map(|player| player.session.ticks()).collect();
    if options.allocations {
        heap::print_allocating_functions();
    }
    println!(
        "session ticks: {:?} to {:?}, open sessions: {}",
        ticks.iter().min(),
        ticks.iter().max(),
        players.iter().filter(|it| !it.session.is_closed()).count()
    );
}

/// Waits until what was queued is sent, which frees it
async fn settle(sessions: usize) {
    // Less than what may be left of each session, or this would hide what isn't freed
    let tolerance = (MAX_KEPT * 1024.0 / 2.0) as usize * sessions;
    let mut before = usize::MAX;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let live = heap::usage().live;
        // The buffers of the connections always change a little
        if live + tolerance > before {
            return;
        }
        before = live;
    }
    panic!("the clients don't get their packets");
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

impl std::fmt::Display for heap::Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mib = |bytes: usize| bytes as f64 / (1024.0 * 1024.0);
        write!(f, "heap {:.1} MiB in {} allocations", mib(self.live), self.live_allocations)
    }
}

impl heap::Usage {
    fn per_session(&self, idle: &Self, options: &Options) -> f64 {
        (self.live as f64 - idle.live as f64) / 1024.0 / options.sessions as f64
    }
}

/// A port that is free for both TCP and UDP, Geyser listens on both
fn free_port() -> u16 {
    let free = || {
        let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        std::net::UdpSocket::bind(("127.0.0.1", port)).map(|_| port)
    };
    (0..100).find_map(|_| free().ok()).expect("a port")
}
