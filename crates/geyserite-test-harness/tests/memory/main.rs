//! What the proxy needs with many players, measured from outside of its process:
//!
//! `cargo test --release -p geyserite-test-harness --test memory -- --image geyserite --memory 64m`
//!
//! Without `--image` it starts the binary of this checkout or of `GEYSERITE_BIN`, which has no limit then.
//! `--players 10,50,100` are the numbers of players to stop at, `--worlds 20` in how many worlds they are,
//! instead of 1, 2, 3 and up to 10 in one and again. `--transport nethernet` lets them connect over WebRTC
//! instead of RakNet. `--mobs 120` and `--seconds 20` are what they see and how long.
//!
//! `--proxy host:19132` takes a proxy that already runs, also in another container or on another machine. It has
//! to connect to `--java-port 25565` of this one. Then only the times are known, not the memory. Its config needs
//! `auth-type: offline` and `validate-bedrock-login: false`, and its environment
//! `GEYSER_RAK_RATE_LIMITING_DISABLED=true`, as everybody comes from the same address.
//!
//! `--peaks 60` measures the peaks instead, see `peaks`: everybody joins within 60 seconds, changes the
//! dimension, leaves and comes back. With `--distance 100` a round trip to the clients takes 100 ms then.
//! `--stall 2` is how many seconds it gets no processor once everybody plays, instead of 1.
//! `--holders 40` adds connections with messages that never get complete, once everybody has joined.
//!
//! `--chunks folder` takes the overworld of a real server, the folder with its `.mca` files. The made up chunks need three
//! to four times as much memory as those, as they can't be packed, and only those of a real server come with light.
//!
//! `--walk yes` lets the players start one after the other, `--walk together` all in the same moment. Results from before
//! `together` existed compare with it, even if they say `yes`.
//!
//! `--waits yes` prints `loaded` once everything is ready and lets the players join after a line on the standard input, so
//! that somebody else can start the proxy then. With `--answers at-once` the clients don't wait 50 to 100 ms with an answer
//! to the proxy, as a real one does, and `trip` is only the time of the proxy. `--moves-every 3` moves each mob in every
//! third tick, as a real server does at most, and not in each.
//!
//! `--late yes` prints every second how late the players answer the Java servers. That shows if a proxy that had no
//! processor for a moment gets going again, and if a vanilla server would have sent somebody away by then.
//!
//! If the proxy ends before, a line tells how many players were in the game by then. `e2e/memory.sh` does all of
//! it with the image of this checkout.
//!
//! Everybody logs in as a real client does, encrypted and compressed. The clients and the Java
//! servers run in this process, which needs a few processors for it. The packets of the servers are the
//! ones of the benchmark `session_load`: a complete join, 289 chunks for each player, then mobs that move 20
//! times a second.
//!
//! The numbers in MiB come from the system. `rss`, `anon` and `file` are `VmRSS`, `RssAnon` and `RssFile` of
//! `/proc/<pid>/status` at the end of a step, `most` is the highest `VmRSS` since the start (`VmHWM`). `group`
//! and `peak` are `memory.current` and `memory.peak` of the container, which is what a limit is about: they
//! have the pages of files, sockets, page tables and the health check in them, a second process every 30 s.
//! `cpu` is the share of a processor for each player. `join` ends when the player stands in the world. `trip`
//! is a keep-alive packet that goes from the server to the proxy and is answered by it, once it did everything
//! that came before.

#![expect(clippy::disallowed_methods, clippy::exit, clippy::print_stdout, clippy::unwrap_used, reason = "it is a test")]

mod answers;
mod distance;
mod holders;
#[path = "../../../geyserite-core/benches/session_load/login.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod login;
mod numbers;
mod peaks;
#[path = "../../../geyserite-core/benches/session_load/peer.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod peer;
#[path = "../hostile/server.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod server;
#[path = "../../../geyserite-core/benches/session_load/traffic.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod traffic;

use std::collections::HashMap;
use std::hash::Hash;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use bytes::Bytes;
use geyserite_core::session::cache::registry::RegistryDefaults;
use geyserite_protocol_java::codec::PacketCodec;
use geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundChunkBatchFinishedPacket, ClientboundChunkBatchStartPacket, ClientboundForgetLevelChunkPacket,
    ClientboundGameEventPacket, ClientboundKeepAlivePacket, ClientboundPlayerInfoUpdatePacket,
    ClientboundSelectKnownPacksPacket, ClientboundSetChunkCacheCenterPacket, GameProfileProperty, KnownPackEntry,
    PlayerListEntry, PlayerListEntryAction,
};
use geyserite_protocol_java::packets::serverbound::{
    ServerboundChunkBatchReceivedPacket, ServerboundKeepAlivePacket, ServerboundMovePlayerPosPacket,
    ServerboundMovePlayerPosRotPacket, ServerboundSelectKnownPacksPacket,
};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use geyserite_test_harness::client::{Client, ClientState, Keeps, Options, Player, Skin, Transport, NEWEST};
use geyserite_test_harness::process::is_original;
use geyserite_test_harness::{proxy_binary, Geyserite, Program};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::lookup_host;
use tokio::sync::watch;
use tokio::time::{interval, sleep, timeout, Instant};
use uuid::Uuid;

use answers::Answers;
use numbers::{at, Numbers};
use peer::Place;
use server::Server;
use traffic::Terrain;

const VIEW_DISTANCE: i32 = 8;
/// That a player knows, as in the benchmark
const RECIPES: i32 = 300;
const CHUNKS: usize = (2 * VIEW_DISTANCE as usize + 1).pow(2);
/// How long a server waits until a player has the first chunks. Afterwards, the answer is lost.
const FIRST_ANSWER: Duration = Duration::from_secs(2);
/// How fast a vanilla server begins to send them. All at once, they would pile up in the proxy.
const CHUNKS_PER_TICK: usize = 9;
const LEVEL_CHUNKS_LOAD_START: u8 = 13;
const TICK: Duration = Duration::from_millis(50);
/// After how many ticks the servers ask if the player is still there. Vanilla asks every 15 seconds.
const QUESTION: i32 = 10;
/// They are far away from each other in one, so that nobody sees a chunk of another world
const CHUNKS_BETWEEN_WORLDS: i32 = 100;
/// How far everybody walks before they turn around, in chunks
const WALKS: i32 = 40;
/// How long it takes to walk through a chunk
const CHUNK_WALK: Duration = Duration::from_secs(4);
/// The players that the player list has besides those of the benchmark
const CROWD: u128 = 90;
/// Nothing that was needed to join counts as what a player needs
const SETTLE: Duration = Duration::from_secs(5);
const PATIENCE: Duration = Duration::from_secs(60);

struct Settings {
    image: Option<String>,
    memory: String,
    processors: String,
    players: Vec<usize>,
    /// How many worlds there are, or 0 for one with 1 player, one with 2 and up to 10, then again
    worlds: usize,
    transport: Transport,
    mobs: i32,
    playing: Duration,
    /// Before the first player and after the last one
    rest: Duration,
    walks: bool,
    /// All start in the same moment, and so all always need new chunks in the same moment
    in_step: bool,
    /// A folder with the region files of a real world
    chunks: Option<PathBuf>,
    /// Whether to print every second how late the players answer
    late: bool,
    /// Where a proxy is that was not started by this
    proxy: Option<String>,
    java_port: u16,
    /// Within how many seconds everybody joins, to measure the peaks instead
    peaks: Option<Duration>,
    /// How long a round trip to the clients takes then
    distance: Duration,
    /// How long the proxy gets no processor then
    stall: Duration,
    /// How many connections keep a message that never gets complete then
    holders: usize,
    /// Whether to wait for a line before the first player
    waits: bool,
    answers_at_once: bool,
    /// In how many ticks each mob moves once
    moves_every: i32,
}

impl Settings {
    fn from_args() -> Result<Self> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let names = [
            "--image",
            "--memory",
            "--cpus",
            "--players",
            "--worlds",
            "--transport",
            "--mobs",
            "--seconds",
            "--rest",
            "--proxy",
            "--java-port",
            "--walk",
            "--chunks",
            "--late",
            "--peaks",
            "--distance",
            "--stall",
            "--holders",
            "--waits",
            "--answers",
            "--moves-every",
        ];
        ensure!(
            args.len().is_multiple_of(2) && args.iter().step_by(2).all(|name| names.contains(&name.as_str())),
            "each of {names:?} takes a value"
        );
        let value =
            |name: &str| args.as_chunks::<2>().0.iter().find(|pair| pair[0] == name).map(|pair| pair[1].clone());
        let number = |name: &str, default: u32| {
            value(name).map_or(Ok(default), |value| value.parse().with_context(|| format!("{name} takes a number")))
        };
        let settings = Self {
            image: value("--image"),
            memory: value("--memory").unwrap_or_else(|| "64m".to_owned()),
            processors: value("--cpus").unwrap_or_else(|| "1".to_owned()),
            players: value("--players")
                .unwrap_or_else(|| "10,50,100".to_owned())
                .split(',')
                .map(|count| count.parse().context("--players takes numbers with commas between them"))
                .collect::<Result<_>>()?,
            worlds: number("--worlds", 0)? as usize,
            transport: match value("--transport").as_deref() {
                None | Some("raknet") => Transport::RakNet,
                Some("nethernet") => Transport::NetherNet,
                Some(_) => bail!("--transport takes raknet or nethernet"),
            },
            mobs: number("--mobs", 120)? as i32,
            playing: Duration::from_secs(number("--seconds", 20)?.into()),
            rest: Duration::from_secs(number("--rest", 5)?.into()),
            walks: match value("--walk").as_deref() {
                None | Some("no") => false,
                Some("yes" | "together") => true,
                Some(_) => bail!("--walk takes yes, no or together"),
            },
            in_step: value("--walk").as_deref() == Some("together"),
            chunks: value("--chunks").map(PathBuf::from),
            late: match value("--late").as_deref() {
                None | Some("no") => false,
                Some("yes") => true,
                Some(_) => bail!("--late takes yes or no"),
            },
            proxy: value("--proxy"),
            peaks: value("--peaks")
                .map(|_| number("--peaks", 0))
                .transpose()?
                .map(|seconds| Duration::from_secs(seconds.into())),
            distance: Duration::from_millis(number("--distance", 0)?.into()),
            stall: Duration::from_secs(number("--stall", 1)?.into()),
            holders: number("--holders", 0)? as usize,
            waits: value("--waits").as_deref() == Some("yes"),
            answers_at_once: value("--answers").as_deref() == Some("at-once"),
            moves_every: number("--moves-every", 1)? as i32,
            java_port: number("--java-port", 25565)?.try_into().context("--java-port takes a port")?,
        };
        ensure!(settings.mobs > 0, "--mobs takes at least 1");
        ensure!(settings.moves_every > 0, "--moves-every takes at least 1");
        let is_near = settings.distance.is_zero();
        ensure!(
            is_near || settings.peaks.is_some() && settings.transport == Transport::RakNet,
            "--distance needs --peaks and RakNet"
        );
        ensure!(settings.players.is_sorted(), "--players takes the smallest number first");
        Ok(settings)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let settings = Settings::from_args()?;
    if let Some(folder) = &settings.chunks {
        println!("{} real chunks", traffic::real::load(folder)?);
    }
    let trips = Trips::default();
    let answers = Arc::new(Answers::default());
    if settings.late {
        tokio::spawn(answers.clone().print());
    }
    let traffic = Arc::new(Traffic::new(&settings));
    let (moves, moved) = watch::channel(0);
    let server = {
        let (trips, worlds, traffic) = (trips.clone(), settings.worlds, traffic.clone());
        let players = settings.players.last().copied().unwrap_or(0);
        // Somebody else's proxy can be on another machine
        let address = match settings.proxy {
            Some(_) => SocketAddr::from((Ipv4Addr::UNSPECIFIED, settings.java_port)),
            None => SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        };
        Server::with_game(address, move |player| {
            play(player, players, worlds, traffic.clone(), trips.clone(), answers.clone(), moved.clone())
        })
        .await?
    };

    if let Some(proxy) = &settings.proxy {
        let address = lookup_host(proxy).await?.find(SocketAddr::is_ipv4).context("--proxy has no IPv4 address")?;
        if settings.waits {
            println!("loaded");
            tokio::task::spawn_blocking(|| std::io::stdin().read_line(&mut String::new())).await??;
        }
        let mut joined = 0;
        let survived = measure(&settings, &server, None, address, &trips, &mut joined).await;
        if survived.is_err() {
            println!("{} It ended with {joined} players", time());
        }
        return survived;
    }

    let directory = tempfile::tempdir()?;
    let binary;
    let program = match &settings.image {
        Some(name) => Program::Image { name, memory: &settings.memory, processors: &settings.processors },
        None => {
            binary = proxy_binary()?;
            Program::Binary(&binary)
        }
    };
    let mut proxy = Geyserite::start_program(program, directory.path(), server.address.port()).await?;
    if let Some(within) = settings.peaks {
        return peaks::measure(&settings, within, &proxy, &moves, &traffic).await;
    }
    let mut joined = 0;
    let address = proxy.address;
    let survived = measure(&settings, &server, Some(&mut proxy), address, &trips, &mut joined).await;
    if survived.is_err() {
        // The process ends a moment after the connections
        sleep(Duration::from_secs(2)).await;
        if proxy.ran_out_of_memory()? {
            println!("The system ended the proxy with {joined} players, as it needed more than {}", settings.memory);
        } else if !proxy.is_running()? {
            println!("The proxy ended with {joined} players");
        }
        println!("The last lines of the log:");
        let log = proxy.log_since(proxy.log_length().saturating_sub(10));
        log.iter().for_each(|line| println!("  {line}"));
    }
    survived
}

async fn measure(
    settings: &Settings,
    server: &Server,
    mut proxy: Option<&mut Geyserite>,
    address: SocketAddr,
    trips: &Trips,
    joined: &mut usize,
) -> Result<()> {
    let process = proxy.as_ref().map(|proxy| proxy.process_id()).transpose()?;
    let numbers = || process.map(Numbers::of).transpose();
    if let (Some(process), Some(proxy)) = (process, &proxy) {
        let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        println!("The program has {:.1} MiB", mib(std::fs::metadata(format!("/proc/{process}/exe"))?.len()));
        if let Some(size) = proxy.image_size()? {
            println!("The image has {:.1} MiB, the limit is {}", mib(size), settings.memory);
        }
    }
    println!("   time {}", Numbers::HEADER);
    sleep(settings.rest).await;
    println!("{} {:>7} {}", time(), 0, shown(&numbers()?));

    let options = Options {
        server: address,
        transport: settings.transport,
        version: NEWEST,
        keeps: Keeps::Nothing,
        keeps_blocks: false,
        downloads_packs: false,
        is_original: is_original(),
        answers_at_once: settings.answers_at_once,
    };
    let mut clients = Vec::new();
    let mut joins = Vec::new();
    let mut walking = 0;
    for &count in &settings.players {
        while clients.len() < count {
            let started = Instant::now();
            let name = format!("Bot{}", clients.len());
            let mut player = Player::new(&name);
            player.skin = Some(skin(clients.len()));
            clients.push(Client::join(player, &options).await?);
            joins.push(started.elapsed());
            *joined = clients.len();
        }
        for client in &clients {
            let all = client.until_within(PATIENCE, "all chunks are there", |state| state.chunks.len() >= CHUNKS).await;
            if all.is_err() {
                let state = client.state();
                println!("{} got {} of {CHUNKS} chunks. {:?}", client.name(), state.chunks.len(), state.problems());
            }
            all?;
        }
        if settings.walks {
            for client in clients.iter().skip(walking) {
                let at = {
                    let at = client.state().position;
                    (at.x, at.z)
                };
                client.patrol([(at.0 + (WALKS * 16) as f32, at.1), at]);
                if !settings.in_step {
                    sleep(CHUNK_WALK / (count - walking) as u32).await;
                }
            }
            walking = clients.len();
        }
        sleep(SETTLE).await;

        trips.lock().unwrap().clear();
        let (before, started) = (numbers()?, Instant::now());
        sleep(settings.playing).await;
        let after = numbers()?;
        let cpu = before.zip(after.as_ref()).map_or("-".to_owned(), |(before, after)| {
            let share =
                after.cpu.saturating_sub(before.cpu).as_secs_f64() / started.elapsed().as_secs_f64() / count as f64;
            format!("{:.2}%", share * 100.0)
        });
        let trips = at(&std::mem::take(&mut *trips.lock().unwrap()), [0.5, 0.99, 1.0]);
        let joins = at(&std::mem::take(&mut joins), [0.5, 1.0]);
        println!("{} {count:>7} {} {cpu:>6}  {joins} | {trips}", time(), shown(&after));

        if let Some(proxy) = &mut proxy {
            ensure!(proxy.is_running()?, "the proxy does not run anymore");
        }
        let seen = clients.iter().map(|client| client.state().chunks.len()).min().unwrap_or(0);
        ensure!(!settings.walks || seen > CHUNKS, "somebody does not get on, or got no new chunks");
        let gone = clients.iter().filter(|client| client.has_ended()).count();
        ensure!(gone == 0 && server.online() == count, "{gone} of {count} players were sent away");
        println!("all {count} are still there");
    }
    for client in clients {
        client.leave().await;
    }
    sleep(settings.rest).await;
    println!("{} {:>7} {}", time(), 0, shown(&numbers()?));
    Ok(())
}

/// Hours, minutes and seconds in UTC, to find a step in what others measure
fn time() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

/// Nothing is known about a process that somebody else started
fn shown(numbers: &Option<Numbers>) -> String {
    numbers.as_ref().map_or_else(|| format!("{:>41}", "-"), ToString::to_string)
}

/// How long the round trips took
type Trips = Arc<Mutex<Vec<Duration>>>;

/// What the servers send, compressed only once for all players. Otherwise the servers would need more of the
/// processor than the proxy.
struct Traffic {
    mobs: i32,
    moves_every: i32,
    /// Whether everybody walks
    walks: bool,
    /// A batch of chunks each, as a vanilla server sends them, and the rest last
    worlds: Mutex<HashMap<Place, Arc<[Bytes]>>>,
    /// The chunks with the same x that somebody saw last, for each world
    columns: Mutex<HashMap<(Place, i32), Bytes>>,
    ticks: Mutex<HashMap<(Place, i32), Bytes>>,
}

impl Traffic {
    /// After as many ticks everything begins again
    const TICKS: i32 = 200;

    fn new(settings: &Settings) -> Self {
        Self {
            mobs: settings.mobs,
            moves_every: settings.moves_every,
            walks: settings.walks,
            worlds: Mutex::default(),
            columns: Mutex::default(),
            ticks: Mutex::default(),
        }
    }

    fn join(&self, place: Place, codec: &mut PacketCodec) -> Result<Arc<[Bytes]>> {
        let mut worlds = self.worlds.lock().unwrap();
        if let Some(world) = worlds.get(&place) {
            return Ok(world.clone());
        }
        let packets = traffic::join(place, VIEW_DISTANCE, self.mobs);
        let (chunks, others) = packets.split_at(CHUNKS);
        let mut parts = Vec::new();
        let mut encode = |packets: &[RawPacket]| -> Result<()> {
            let mut bytes = Vec::new();
            for packet in packets {
                bytes.extend_from_slice(&codec.encode(packet)?);
            }
            parts.push(bytes.into());
            Ok(())
        };
        for chunks in chunks.chunks(CHUNKS_PER_TICK) {
            let start = traffic::packet(ClientboundChunkBatchStartPacket);
            let end = traffic::packet(ClientboundChunkBatchFinishedPacket { batch_size: chunks.len() as i32 });
            encode(&[&[start], chunks, &[end]].concat())?;
        }
        encode(others)?;
        Ok(worlds.entry(place).or_insert_with(|| parts.into()).clone())
    }

    fn tick(&self, place: Place, tick: i32, codec: &mut PacketCodec) -> Result<Bytes> {
        let tick = tick % Self::TICKS;
        encoded(&self.ticks, (place, tick), codec, || {
            if !self.walks {
                return traffic::tick(place, tick, self.mobs);
            }
            // The blocks that change are where the player is by then
            let mut packets = traffic::moves_every(tick, self.mobs, self.moves_every);
            packets.extend(traffic::metadata(tick, self.mobs / 6));
            if tick % 5 == 0 {
                packets.extend(traffic::scores(tick));
            }
            packets
        })
    }
}

impl Traffic {
    /// The chunks that come into view at this x
    fn column(&self, place: Place, x: i32, codec: &mut PacketCodec) -> Result<Bytes> {
        // The others of the world come right behind
        self.columns
            .lock()
            .unwrap()
            .retain(|(other, at), _| *other != place || (at - x).abs() % (2 * VIEW_DISTANCE) < 4);
        encoded(&self.columns, (place, x), codec, || {
            let terrain = |z| if (x + z) % 4 == 0 { Terrain::Mixed } else { Terrain::Surface };
            (-VIEW_DISTANCE..=VIEW_DISTANCE).map(|z| traffic::chunk(x, z, terrain(z))).collect()
        })
    }
}

/// All connections compress in the same way, and none is encrypted.
fn encoded<K: Eq + Hash>(
    known: &Mutex<HashMap<K, Bytes>>,
    key: K,
    codec: &mut PacketCodec,
    packets: impl FnOnce() -> Vec<RawPacket>,
) -> Result<Bytes> {
    let mut known = known.lock().unwrap();
    if let Some(bytes) = known.get(&key) {
        return Ok(bytes.clone());
    }
    let mut bytes = Vec::new();
    for packet in packets() {
        bytes.extend_from_slice(&codec.encode(&packet)?);
    }
    Ok(known.entry(key).or_insert(bytes.into()).clone())
}

/// Half of the players made a character in the game, the others chose a picture
fn skin(player: usize) -> Skin {
    let skin = login::client_data(player).skin;
    Skin {
        pixels: skin.skin_data.clone(),
        size: skin.skin_image_width as usize,
        geometry: skin.geometry_data.clone(),
        is_persona: skin.persona_skin,
        animations: skin.animations.iter().map(|animation| animation.image_data.clone()).collect(),
    }
}

/// Everybody of a full server is in the player list, but most of them are somewhere else
fn crowd() -> ClientboundPlayerInfoUpdatePacket {
    use PlayerListEntryAction as Action;
    let entry = |index: u128| {
        let id = Uuid::from_u128(0x6000_0000 + index);
        let textures = format!(
            r#"{{"timestamp":1790000000000,"profileId":"{}","profileName":"Crowd{index}","signatureRequired":true,"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/crowd{index}"}}}}}}"#,
            id.simple(),
        );
        PlayerListEntry {
            name: Some(format!("Crowd{index}")),
            properties: vec![GameProfileProperty {
                name: "textures".into(),
                value: base64::engine::general_purpose::STANDARD.encode(textures),
                signature: Some("A".repeat(684)),
            }],
            listed: true,
            latency: 20,
            ..PlayerListEntry::new(id)
        }
    };
    ClientboundPlayerInfoUpdatePacket {
        actions: Action::new(
            Action::ADD_PLAYER | Action::UPDATE_LISTED | Action::UPDATE_LATENCY | Action::UPDATE_GAME_MODE,
        ),
        entries: (0..CROWD).map(entry).collect(),
    }
}

/// The world of a player, as on a proxy for many servers
fn world(player: usize, players: usize, worlds: usize) -> i32 {
    if worlds > 0 {
        return (player * worlds / players) as i32;
    }
    let (mut world, mut others) = (0, player);
    while others > world % 10 {
        others -= world % 10 + 1;
        world += 1;
    }
    world as i32
}

/// As many chunks in each tick as a vanilla server, and as many batches without an answer: one until the client
/// has answered, then ten (`PlayerChunkSender`). The first one comes a tick after what was before it, as a real server
/// sends chunks at the end of a tick. In the same moment, the original Geyser may still be on its way from the configuration
/// to the game and forgets its answer (`GeyserSession.sendDownstreamPacket`), so nobody would send anything anymore. On a busy
/// machine and through ViaProxy, even a tick later it can be too early. So the first answer is only waited for so long.
async fn send_world(player: &mut server::Player, traffic: &Traffic, place: Place) -> Result<()> {
    let game = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("the game has packets")?;
    let answer = game.get_serverbound_id::<ServerboundChunkBatchReceivedPacket>().context("a packet of the game")?;
    let world = traffic.join(place, &mut player.codec)?;
    let mut ticks = interval(TICK);
    ticks.tick().await;
    let (mut unanswered, mut most) = (0, 1);
    for part in world.iter() {
        ticks.tick().await;
        while unanswered >= most {
            let patience = if most == 1 { FIRST_ANSWER } else { Duration::MAX };
            let Ok(read) = timeout(patience, player.stream.read_buf(&mut player.received)).await else {
                println!("{} did not answer to the first chunks", player.name);
                (unanswered, most) = (0, 10);
                break;
            };
            ensure!(read? > 0, "the player left");
            while let Some(packet) = player.codec.decode(&mut player.received)? {
                if packet.id == answer {
                    (unanswered, most) = (unanswered - 1, 10);
                }
            }
        }
        player.stream.write_all(part).await?;
        unanswered += 1;
    }
    Ok(())
}

/// For a proxy that speaks another version, through something that translates
static WHOLE_CONFIGURATION: LazyLock<Vec<RawPacket>> =
    LazyLock::new(|| login::configuration(Some(&RegistryDefaults::read())));

/// Whether the client has the registries of this version itself, as a server asks before it sends them
/// (`SynchronizeRegistriesTask`). One of another version doesn't.
async fn knows_vanilla(player: &mut server::Player) -> Result<bool> {
    let configuration = ProtocolState::Configuration;
    let pack =
        KnownPackEntry { namespace: "minecraft".into(), id: "core".into(), version: MINECRAFT_VERSION.to_owned() };
    player.send(configuration, &ClientboundSelectKnownPacksPacket { known_packs: vec![pack] }).await?;
    let packets = MINECRAFT_CODEC.get_registry(configuration).context("the configuration has packets")?;
    let answer = packets.get_serverbound_id::<ServerboundSelectKnownPacksPacket>().context("a packet of it")?;
    loop {
        let mut packet = player.read().await?;
        if packet.id == answer {
            return Ok(!ServerboundSelectKnownPacksPacket::deserialize(&mut packet.data)?.known_packs.is_empty());
        }
    }
}

/// The game of a Java server for one player
async fn play(
    mut player: server::Player,
    players: usize,
    worlds: usize,
    traffic: Arc<Traffic>,
    trips: Trips,
    answers: Arc<Answers>,
    mut moves: watch::Receiver<i32>,
) -> Result<()> {
    moves.mark_unchanged();
    if !player.log_in().await? {
        return Ok(());
    }
    let index: usize = player.name.trim_start_matches("Bot").parse()?;
    let place = Place(world(index, players, worlds) * CHUNKS_BETWEEN_WORLDS);
    let configuration = if knows_vanilla(&mut player).await? { &login::CONFIGURATION } else { &WHOLE_CONFIGURATION };
    for packet in configuration.iter() {
        player.stream.write_all(&player.codec.encode(packet)?).await?;
    }
    player.until_configured().await?;
    for packet in login::game(index, place, RECIPES, false) {
        player.stream.write_all(&player.codec.encode(&packet)?).await?;
    }
    player.send(ProtocolState::Game, &crowd()).await?;
    player
        .send(ProtocolState::Game, &ClientboundGameEventPacket { event: LEVEL_CHUNKS_LOAD_START, value: 0.0 })
        .await?;
    player.send(ProtocolState::Game, &ClientboundSetChunkCacheCenterPacket { chunk_x: place.0, chunk_z: 0 }).await?;
    send_world(&mut player, &traffic, place).await?;

    let game = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("the game has packets")?;
    let keep_alive = game.get_serverbound_id::<ServerboundKeepAlivePacket>().context("a packet of the game")?;
    let moved = game.get_serverbound_id::<ServerboundMovePlayerPosPacket>().context("a packet of the game")?;
    let moved_and_turned =
        game.get_serverbound_id::<ServerboundMovePlayerPosRotPacket>().context("a packet of the game")?;
    // The chunk of the player, the server sends the ones around it
    let mut center = place.0;
    let started = Instant::now();
    let mut ticks = interval(TICK);
    let mut tick = 0;
    let mut questions = answers.of(index);
    loop {
        tokio::select! {
            read = player.stream.read_buf(&mut player.received) => {
                if read? == 0 {
                    return Ok(());
                }
                while let Some(mut packet) = player.codec.decode(&mut player.received)? {
                    if packet.id == keep_alive {
                        let sent = ServerboundKeepAlivePacket::deserialize(&mut packet.data)?.id;
                        trips.lock().unwrap().push(started.elapsed().saturating_sub(Duration::from_micros(sent as u64)));
                        questions.answered(TICK * QUESTION as u32);
                    }
                    let x = if packet.id == moved {
                        ServerboundMovePlayerPosPacket::deserialize(&mut packet.data)?.x
                    } else if packet.id == moved_and_turned {
                        ServerboundMovePlayerPosRotPacket::deserialize(&mut packet.data)?.x
                    } else {
                        continue;
                    };
                    let chunk = (x / 16.0).floor() as i32;
                    while traffic.walks && chunk != center {
                        let step = (chunk - center).signum();
                        let gone = center - step * VIEW_DISTANCE;
                        center += step;
                        player.send(ProtocolState::Game, &ClientboundSetChunkCacheCenterPacket { chunk_x: center, chunk_z: 0 }).await?;
                        for z in -VIEW_DISTANCE..=VIEW_DISTANCE {
                            player.send(ProtocolState::Game, &ClientboundForgetLevelChunkPacket { x: gone, z }).await?;
                        }
                        let column = traffic.column(place, center + step * VIEW_DISTANCE, &mut player.codec)?;
                        player.stream.write_all(&column).await?;
                    }
                }
            }
            Ok(()) = moves.changed() => {
                let count = *moves.borrow_and_update();
                for packet in peaks::other_dimension(place, count) {
                    player.stream.write_all(&player.codec.encode(&packet)?).await?;
                }
                send_world(&mut player, &traffic, peaks::away(place)).await?;
            }
            due = ticks.tick() => {
                tick += 1;
                player.stream.write_all(&traffic.tick(place, tick, &mut player.codec)?).await?;
                if traffic.walks {
                    for packet in traffic::block_updates(Place(center), tick) {
                        player.stream.write_all(&player.codec.encode(&packet)?).await?;
                    }
                }
                if tick % QUESTION == 0 {
                    questions.asked(due);
                    let id = started.elapsed().as_micros() as i64;
                    let packet = traffic::packet(ClientboundKeepAlivePacket { id });
                    player.stream.write_all(&player.codec.encode(&packet)?).await?;
                }
            }
        }
    }
}
