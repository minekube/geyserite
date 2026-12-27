//! Measures what the other players on a server cost everyone: the player list, advancements and what
//! a session always has.
//!
//! `cargo bench -p geyserite-core --bench player_memory -- [--players 100]`
//!
//! Counts the bytes that are allocated, and the most there were at one moment. The clients run in a
//! second process, see `session_load`.

#![expect(clippy::exit, clippy::print_stdout, clippy::unwrap_used, reason = "it is a benchmark")]

#[path = "../session_load/peer.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod peer;

use std::alloc::{GlobalAlloc, Layout, System};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::{Listener, ListenerConfig, RakNetConfig};
use bytes::BytesMut;
use geyserite_core::auth::SkinData;
use geyserite_core::config::GeyserConfig;
use geyserite_core::network::java_handler::JavaPacketHandler;
use geyserite_core::network::DEFAULT_BEDROCK_PROTOCOL;
use geyserite_core::session::GeyserSession;
use geyserite_core::skin::manager::handle_bedrock_skin;
use geyserite_core::skin::picture::Picture;
use geyserite_core::Geyser;
use geyserite_protocol_java::data::{DataComponents, ItemStackTemplate};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{
    AdvancementData, AdvancementDisplayDataProto, ClientboundPlayerInfoRemovePacket, ClientboundPlayerInfoUpdatePacket,
    ClientboundSetDisplayObjectivePacket, ClientboundSetObjectivePacket, ClientboundSetPlayerTeamPacket,
    ClientboundSetScorePacket, ClientboundTrackedWaypointPacket, ClientboundUpdateAdvancementsPacket, CollisionRule,
    CriterionProgress, NameTagVisibility, ObjectiveAction, PlayerListEntry, PlayerListEntryAction, ScoreType,
    ScoreboardPosition, TeamAction, WaypointData, WaypointIcon, WaypointOperation,
};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use uuid::Uuid;

use peer::{Peers, Place};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
/// Also those that are gone again
static MADE: AtomicUsize = AtomicUsize::new(0);

struct Counting;

#[global_allocator]
static HEAP: Counting = Counting;

fn add(size: usize) {
    let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

// SAFETY: everything is done by the allocator of the system
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(layout.size());
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        MADE.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller promised what the real allocator wants
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        ALLOCATIONS.fetch_sub(1, Ordering::Relaxed);
        // SAFETY: the caller promised what the real allocator wants
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // Both may exist for a moment
        add(new_size);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller promised what the real allocator wants
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

/// Prints how much more was used at most since [`Self::start`], and how much is still used
struct Measurement {
    live: usize,
    allocations: usize,
}

impl Measurement {
    fn start() -> Self {
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        Self { live, allocations: ALLOCATIONS.load(Ordering::Relaxed) }
    }

    async fn print(self, name: &str) {
        let (mut live, mut still) = (0, 0);
        // Everything is sent when nothing changes anymore
        while still < 5 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let now = LIVE.load(Ordering::Relaxed);
            still = if now.abs_diff(live) < 4096 { still + 1 } else { 0 };
            live = now;
        }
        let kib = |bytes: usize| (bytes as f64 - self.live as f64) / 1024.0;
        println!(
            "{name:<44} at most {:>9.1} KiB, then {:>8.1} KiB in {:>6} allocations",
            kib(PEAK.load(Ordering::Relaxed)),
            kib(live),
            ALLOCATIONS.load(Ordering::Relaxed) as isize - self.allocations as isize,
        );
    }
}

struct Player {
    session: Arc<GeyserSession>,
    java: Arc<JavaPacketHandler>,
}

impl Player {
    async fn join(listener: &mut Listener, peers: &Peers) -> Self {
        peers.connect(Place(0));
        let connection = listener.accept().await.expect("the client connects");
        peer::secure(&connection);
        let geyser = Geyser::instance();
        let translators = geyser.inventory_translator_registry().clone();
        let session = Arc::new(GeyserSession::new(connection, DEFAULT_BEDROCK_PROTOCOL, translators));
        session.set_self_ref(&session);
        session.start_event_loop();
        geyser.session_manager().add_pending_session(session.clone());
        session.set_logged_in(true);
        session.connect();
        session.set_spawned(true);
        Self { java: Arc::new(JavaPacketHandler::new(session.clone())), session }
    }

    fn receive(&self, packet: &RawPacket) {
        let (java, packet) = (self.java.clone(), packet.clone());
        self.session.execute_in_event_loop(move |_| java.handle_packet(packet));
    }
}

fn main() {
    if let Some(port) = peer::server_port_from_args() {
        return peer::run(port);
    }
    let folder = tempfile::tempdir().expect("a temporary folder");
    std::env::set_current_dir(&folder).expect("the temporary folder exists");
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("a runtime");
    let args: Vec<String> = std::env::args().collect();
    let players = args.iter().position(|arg| arg == "--players").and_then(|index| args.get(index + 1));
    runtime.block_on(run(players.map_or(100, |players| players.parse().expect("a number"))));
    std::process::exit(0);
}

async fn run(player_count: usize) {
    let config = GeyserConfig { enable_metrics: false, ..Default::default() };
    Geyser::init(config, None);
    geyserite_core::registry::ItemRegistries::load();
    let raknet = RakNetConfig {
        transport: ListenerConfig { max_mtu: 1400, ..Default::default() },
        broadcast_port: 0,
        status: Box::new(|_| unreachable!("the clients know the server")),
        is_proxy: Box::new(|_| true),
        accepts: Box::new(|_, _| true),
    };
    let mut listener =
        Listener::bind(SocketAddr::from(([127, 0, 0, 1], free_port())), raknet).await.expect("a listener");
    let peers = Peers::start(listener.address().port());

    let mut players = vec![Player::join(&mut listener, &peers).await];
    tokio::time::sleep(Duration::from_secs(1)).await;
    let translators = Geyser::instance().inventory_translator_registry().clone();
    let mut connections = Vec::new();
    for _ in 0..10 {
        peers.connect(Place(0));
        connections.push(listener.accept().await.expect("the client connects"));
    }
    let measurement = Measurement::start();
    let new = |connection| Arc::new(GeyserSession::new(connection, DEFAULT_BEDROCK_PROTOCOL, translators.clone()));
    let sessions: Vec<_> = connections.into_iter().map(new).collect();
    measurement.print("10 sessions without their connection").await;
    drop(sessions);
    tokio::time::sleep(Duration::from_secs(1)).await;

    let measurement = Measurement::start();
    for _ in 0..player_count {
        players.push(Player::join(&mut listener, &peers).await);
    }
    measurement.print(&format!("{player_count} sessions")).await;

    let everyone = |packet: &RawPacket| players.iter().skip(1).for_each(|player| player.receive(packet));
    let one = |packet: &RawPacket| players[0].receive(packet);

    for count in [100, 1000] {
        let measurement = Measurement::start();
        one(&list(count));
        measurement.print(&format!("{count} names in the list of one player")).await;
        let measurement = Measurement::start();
        one(&unlist(count));
        measurement.print("they leave").await;
    }
    let names = list(100);
    let measurement = Measurement::start();
    everyone(&names);
    measurement.print(&format!("100 names for {player_count} players at once")).await;

    everyone(&unlist(100));
    tokio::time::sleep(Duration::from_secs(1)).await;
    let names = list(1000);
    let measurement = Measurement::start();
    everyone(&names);
    measurement.print(&format!("1000 names for {player_count} players at once")).await;

    // What Bedrock players bring. Half of them have the same skin, the others drew their own.
    for index in 0..2 {
        let logins: Vec<_> = (0..100).map(bedrock_skin).collect();
        let measurement = Measurement::start();
        for (player, login) in logins.iter().enumerate() {
            handle_bedrock_skin(uuid(player), login);
        }
        measurement.print(["skins of 100 Bedrock players, 128x128", "again"][index]).await;
    }

    let measurement = Measurement::start();
    // What nobody else has, as for custom geometries
    let noise = |player: usize| {
        let byte = |index: usize| {
            ((index * 8 + player) as u32).wrapping_mul(0x9E37_79B9).rotate_left(11).wrapping_mul(0x85EB_CA6B) >> 24
        };
        (0..500_000).map(|index| byte(index) as u8).collect::<Vec<_>>()
    };
    drop((0..63).map(|player| Picture::new(&noise(player))).collect::<Vec<_>>());
    measurement.print("63 pictures of 500 KB nobody has anymore").await;

    // Everybody sees where the others are, as on every vanilla server
    let waypoint = |index: usize| {
        packet(ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            uuid: Some(uuid(index)),
            id: None,
            icon: WaypointIcon { style: "minecraft:default".into(), color: None },
            data: WaypointData::Azimuth { angle: index as f32 / 20.0 },
        })
    };
    for count in [100, 1000] {
        let waypoints: Vec<_> = (0..count).map(waypoint).collect();
        let measurement = Measurement::start();
        waypoints.iter().for_each(one);
        measurement.print(&format!("waypoints of {count} players")).await;
    }

    // As plugins do it that sort the player list or show ranks
    let team = |index: usize| {
        packet(ClientboundSetPlayerTeamPacket {
            team_name: format!("{index:03}_team"),
            action: TeamAction::Create,
            display_name: Some(r#"{"text":""}"#.into()),
            player_prefix: Some(r#"{"text":"[Member] ","color":"gray"}"#.into()),
            player_suffix: Some(r#"{"text":""}"#.into()),
            friendly_fire: true,
            see_friendly_invisibles: false,
            name_tag_visibility: Some(NameTagVisibility::Always),
            collision_rule: Some(CollisionRule::Always),
            color: None,
            players: vec![format!("Player{index:06}")],
        })
    };
    let teams: Vec<_> = (0..100).map(team).collect();
    let measurement = Measurement::start();
    teams.iter().for_each(&everyone);
    measurement.print(&format!("100 teams of one player for {player_count} players")).await;

    // 15 lines, all of them change with every tick
    let changes: Vec<_> = (0..20).flat_map(|tick| (0..15).map(move |line| sidebar_line(tick, line))).collect();
    one(&packet(ClientboundSetObjectivePacket {
        name: "sidebar".into(),
        action: ObjectiveAction::Add,
        display_name: Some(r#"{"text":"Sidebar"}"#.into()),
        score_type: Some(ScoreType::Integer),
        number_format: None,
    }));
    one(&packet(ClientboundSetDisplayObjectivePacket {
        position: ScoreboardPosition::Sidebar,
        name: "sidebar".into(),
    }));
    players[0].session.wait_for_event_loop().await;
    let measurement = Measurement::start();
    changes[..15].iter().for_each(one);
    measurement.print("a sidebar of 15 lines").await;
    // As many servers show the health in the player list
    one(&names);
    one(&packet(ClientboundSetObjectivePacket {
        name: "health".into(),
        action: ObjectiveAction::Add,
        display_name: Some(r#"{"text":"Health"}"#.into()),
        score_type: Some(ScoreType::Hearts),
        number_format: None,
    }));
    one(&packet(ClientboundSetDisplayObjectivePacket {
        position: ScoreboardPosition::PlayerList,
        name: "health".into(),
    }));
    players[0].session.wait_for_event_loop().await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let measurement = Measurement::start();
    for index in 0..100 {
        one(&packet(ClientboundSetScorePacket {
            owner: format!("Player{index:06}"),
            objective: "health".into(),
            value: 20,
            display: None,
            number_format: None,
        }));
    }
    measurement.print("health of 100 players in the list").await;
    let java = players[0].java.clone();
    players[0].session.execute_in_event_loop(move |_| {
        for round in 0..2 {
            let (made, start) = (MADE.load(Ordering::Relaxed), Instant::now());
            changes.iter().for_each(|change| java.handle_packet(change.clone()));
            let (count, made) = (changes.len(), MADE.load(Ordering::Relaxed) - made);
            let time = start.elapsed().as_secs_f64() * 1e6 / count as f64;
            println!(
                "a changed line of the sidebar, round {round}        {:>5} allocations, {time:.1} us (dev build)",
                made / count
            );
        }
    });
    players[0].session.wait_for_event_loop().await;

    for name in ["advancements of one player", "the same for another one"] {
        let packet = advancements();
        let measurement = Measurement::start();
        players[usize::from(name.starts_with("the"))].receive(&packet);
        measurement.print(name).await;
    }
    let packet = advancements();
    let measurement = Measurement::start();
    everyone(&packet);
    measurement.print(&format!("the same again for {player_count} players")).await;
}

fn free_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").and_then(|socket| socket.local_addr()).expect("a port").port()
}

fn packet<P: MinecraftPacket>(packet: P) -> RawPacket {
    let codec = MINECRAFT_CODEC.get_registry(ProtocolState::Game).expect("the packets of the game");
    let id = codec.get_clientbound_id::<P>().expect("a packet of the server");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(id, data.freeze())
}

/// Has shades of a few colors, as if somebody drew it
fn bedrock_skin(player: usize) -> SkinData {
    let player = if player % 2 == 0 { 0 } else { player };
    let pixel = |index: usize| {
        let (x, y) = (index % 128, index / 128);
        let random = |value: usize| {
            (value as u32).wrapping_mul(0x9E37_79B9).rotate_left(13).wrapping_mul(0x85EB_CA6B) as usize >> 8
        };
        let area = random(player * 10_000 + x / 16 + y / 16 * 8);
        let shade = random(player * 7 + index) % 4 * 6;
        [(area % 200 + shade) as u8, (area / 200 % 200 + shade) as u8, (area / 40_000 % 200 + shade) as u8, 255]
    };
    SkinData {
        skin_id: format!("skin {player}"),
        skin_data: (0..128 * 128).flat_map(pixel).collect(),
        geometry_data: include_str!("../../resources/bedrock/geometries/geo.json").into(),
        ..Default::default()
    }
}

fn sidebar_line(tick: i32, line: i32) -> RawPacket {
    let display = match line % 3 {
        0 => format!(
            r##"{{"text":"Kills: ","color":"#ffaa00","extra":[{{"text":"{tick}","color":"white","bold":true}}]}}"##
        ),
        1 => format!(r#"{{"text":"§aCoins: §f{tick}"}}"#),
        _ => format!(
            r#"{{"text":"","extra":[{{"text":"Line "}},{{"text":"{line}","color":"red"}},{{"text":" {tick}"}}]}}"#
        ),
    };
    packet(ClientboundSetScorePacket {
        owner: format!("line {line}"),
        objective: "sidebar".into(),
        value: line,
        display: Some(display),
        number_format: None,
    })
}

fn uuid(index: usize) -> Uuid {
    Uuid::from_u128(0x4000_8000_0000_0000_0000 | index as u128)
}

fn list(count: usize) -> RawPacket {
    let entry = |index| PlayerListEntry {
        name: Some(format!("Player{index:06}")),
        listed: true,
        ..PlayerListEntry::new(uuid(index))
    };
    packet(ClientboundPlayerInfoUpdatePacket {
        actions: PlayerListEntryAction::new(PlayerListEntryAction::ADD_PLAYER | PlayerListEntryAction::UPDATE_LISTED),
        entries: (0..count).map(entry).collect(),
    })
}

fn unlist(count: usize) -> RawPacket {
    packet(ClientboundPlayerInfoRemovePacket { profile_ids: (0..count).map(uuid).collect() })
}

/// As many as vanilla has, of about the same size. A player who has them all sees all of them.
fn advancements() -> RawPacket {
    let id = |index: usize| format!("minecraft:adventure/advancement_{index}");
    let criteria = |index: usize| -> Vec<String> {
        // A few have a criterion for every biome or mob
        let count = if index % 25 == 0 { 40 } else { 2 };
        (0..count).map(|criterion| format!("minecraft:criterion_{criterion}")).collect()
    };
    let advancement = |index: usize| AdvancementData {
        id: id(index),
        parent: (index % 25 != 0).then(|| id(index - 1)),
        display: Some(AdvancementDisplayDataProto {
            title: format!(r#"{{"translate":"advancements.adventure.advancement_{index}.title"}}"#),
            description: format!(r#"{{"translate":"advancements.adventure.advancement_{index}.description"}}"#),
            icon: ItemStackTemplate { item_id: 1, count: 1, data_components: DataComponents::new() },
            frame_type: 0,
            flags: 0,
            background: None,
        }),
        x: 0.0,
        y: 0.0,
        requirements: criteria(index).into_iter().map(|criterion| vec![criterion]).collect(),
        sends_telemetry: false,
    };
    let progress = |index: usize| {
        let criterion = |criterion| CriterionProgress { criterion, achieved: Some(1) };
        (id(index), criteria(index).into_iter().map(criterion).collect())
    };
    packet(ClientboundUpdateAdvancementsPacket {
        reset: true,
        advancements: (0..127).map(advancement).collect(),
        removed: Vec::new(),
        progress: (0..127).map(progress).collect(),
        show_advancements: false,
    })
}
