//! `--peaks 0`: what the proxy needs at most when everybody does the same at once
//!
//! All players of `--players` join within as many seconds, are sent to another dimension with new chunks at
//! the same moment, stand there while the proxy gets no processor for a while, leave, and come back at once.
//! `most` is the highest `RssAnon`, looked at every 5 ms.
//!
//! With `GEYSER_PROFILING_PORT=<port>` it also shows what the memory was made of at the largest of the profiles
//! that it takes all the time. They cost time and memory, so the numbers of such a run are only shares.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::join_all;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundPlayerPositionPacket, ClientboundRespawnPacket, GameMode, PlayerSpawnInfo, PositionFlags, Vec3d,
};

use geyserite_protocol_java::crypt::ConnectionSettings;

use super::*;

/// How far away the new chunks are
const AWAY: i32 = 30;
/// So many lines of a profile say enough
const LINES: usize = 45;

/// Looks at the process all the time
struct Watcher {
    most: Arc<Mutex<(u64, Instant)>>,
    profile: Arc<Mutex<(u64, String)>>,
    running: Arc<AtomicBool>,
}

fn anon(process: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{process}/status")).ok()?;
    let line = status.lines().find_map(|line| line.strip_prefix("RssAnon:"))?;
    Some(line.trim_end_matches("kB").trim().parse::<u64>().ok()? * 1024)
}

/// The text of the program about its heap, and how many bytes that has
fn heap_profile(port: u16) -> Option<(u64, String)> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    stream.write_all(b"GET /heap.txt HTTP/1.1\r\nHost: localhost\r\n\r\n").ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    let text = answer.split_once("\r\n\r\n")?.1;
    Some((text.split(' ').next()?.parse().ok()?, text.to_owned()))
}

impl Watcher {
    fn start(process: u32) -> Self {
        let watcher = Self {
            most: Arc::new(Mutex::new((0, Instant::now()))),
            profile: Arc::default(),
            running: Arc::new(AtomicBool::new(true)),
        };
        let (most, running) = (watcher.most.clone(), watcher.running.clone());
        std::thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                let Some(now) = anon(process) else { return };
                let mut most = most.lock().unwrap();
                if now > most.0 {
                    *most = (now, Instant::now());
                }
                drop(most);
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        if let Some(port) = std::env::var("GEYSER_PROFILING_PORT").ok().and_then(|port| port.parse().ok()) {
            let (profile, running) = (watcher.profile.clone(), watcher.running.clone());
            std::thread::spawn(move || {
                while running.load(Ordering::Relaxed) {
                    if let Some(now) = heap_profile(port) {
                        let mut profile = profile.lock().unwrap();
                        if now.0 > profile.0 {
                            *profile = now;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }
        watcher
    }

    fn begin(&self) -> Instant {
        *self.most.lock().unwrap() = (0, Instant::now());
        *self.profile.lock().unwrap() = Default::default();
        Instant::now()
    }

    fn end(&self, process: u32, step: &str, started: Instant, times: &[Duration]) {
        let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        let (most, at_most) = *self.most.lock().unwrap();
        println!(
            "{} {step:<28} most {:>6.1} MiB after {:>5.1} s, then {:>6.1} | {}",
            time(),
            mib(most),
            (at_most - started).as_secs_f64(),
            anon(process).map_or(0.0, mib),
            at(times, [0.5, 0.99, 1.0]),
        );
        let (bytes, profile) = std::mem::take(&mut *self.profile.lock().unwrap());
        if bytes > 0 {
            println!("  the largest profile has {:.1} MiB", mib(bytes));
            for part in ["In this project", "With all they call"] {
                let lines = profile.lines().skip_while(|line| !line.starts_with(part)).take(LINES);
                lines.for_each(|line| println!("  {line}"));
            }
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

async fn join(index: usize, wait: Duration, options: &Options) -> Result<(Client, Duration)> {
    sleep(wait).await;
    let started = Instant::now();
    let mut player = Player::new(&format!("Bot{index}"));
    player.skin = Some(skin(index));
    let client = Client::join(player, options).await?;
    let took = started.elapsed();
    client.until_within(PATIENCE, "all chunks are there", |state| state.chunks.len() >= CHUNKS).await?;
    Ok((client, took))
}

/// Everybody joins within this time. Says who didn't get in.
async fn all_join(count: usize, within: Duration, options: &Options) -> (Vec<Client>, Vec<Duration>) {
    let joins = (0..count).map(|index| join(index, within * index as u32 / count as u32, options));
    let (mut clients, mut times, mut problems) = (Vec::new(), Vec::new(), Vec::new());
    for joined in join_all(joins).await {
        match joined {
            Ok((client, took)) => {
                clients.push(client);
                times.push(took);
            }
            Err(error) => problems.push(format!("{error:#}")),
        }
    }
    if !problems.is_empty() {
        println!("  {} of {count} did not get in, the first one: {}", problems.len(), problems[0]);
    }
    (clients, times)
}

fn still_there(clients: &[Client]) {
    let gone = clients.iter().filter(|client| client.has_ended()).count();
    if gone > 0 {
        println!("  {gone} of {} players were sent away", clients.len());
    }
}

/// As when others need all processors of the machine, or the container used up its share of them
async fn signal(process: u32, name: &str) -> Result<()> {
    let done = tokio::process::Command::new("kill").args([name, &process.to_string()]).status().await?;
    ensure!(done.success(), "kill {name} failed");
    Ok(())
}

pub async fn measure(
    settings: &Settings,
    within: Duration,
    proxy: &Geyserite,
    moves: &watch::Sender<i32>,
    traffic: &Traffic,
) -> Result<()> {
    let process = proxy.process_id()?;
    let server = match settings.distance {
        Duration::ZERO => proxy.address,
        distance => distance::far_from(proxy.address, distance).await?,
    };
    let options = Options {
        server,
        transport: settings.transport,
        version: NEWEST,
        keeps: Keeps::Nothing,
        keeps_blocks: false,
        downloads_packs: false,
        is_original: is_original(),
        answers_at_once: false,
    };
    let count = *settings.players.last().context("--players is empty")?;
    // The Java server would be what everybody waits for
    let mut codec = PacketCodec::new();
    codec.apply(&ConnectionSettings { compression: Some(256), ..Default::default() });
    for player in 0..count {
        let place = Place(world(player, count, settings.worlds) * CHUNKS_BETWEEN_WORLDS);
        traffic.join(place, &mut codec)?;
        traffic.join(away(place), &mut codec)?;
    }
    let watcher = Watcher::start(process);
    let started = watcher.begin();
    sleep(settings.rest).await;
    watcher.end(process, "nobody", started, &[]);

    let started = watcher.begin();
    let (clients, times) = all_join(count, within, &options).await;
    sleep(SETTLE).await;
    watcher.end(process, &format!("{count} join within {} s", within.as_secs()), started, &times);
    still_there(&clients);

    let mut holders = None;
    if settings.holders > 0 {
        let started = watcher.begin();
        holders = Some(holders::Holders::start(settings.holders, proxy.address).await?);
        sleep(SETTLE).await;
        watcher.end(process, &format!("{} hold back a message", settings.holders), started, &[]);
        still_there(&clients);
    }

    let started = watcher.begin();
    moves.send_modify(|moves| *moves += 1);
    let times = join_all(clients.iter().map(|client| async {
        let is_new = |x: i32| {
            x.rem_euclid(CHUNKS_BETWEEN_WORLDS) > AWAY / 2 && x.rem_euclid(CHUNKS_BETWEEN_WORLDS) < AWAY * 3 / 2
        };
        let all = |state: &ClientState| state.chunks.keys().filter(|(x, _)| is_new(*x)).count() >= CHUNKS;
        client.until_within(PATIENCE, "all chunks of the other dimension are there", all).await?;
        Ok::<_, anyhow::Error>(started.elapsed())
    }))
    .await;
    let problems: Vec<_> = times.iter().filter_map(|time| time.as_ref().err()).collect();
    if let Some(problem) = problems.first() {
        println!("  {} players did not get there, the first one: {problem:#}", problems.len());
    }
    let times: Vec<_> = times.iter().filter_map(|time| time.as_ref().ok().copied()).collect();
    sleep(SETTLE).await;
    watcher.end(process, "all change the dimension", started, &times);
    still_there(&clients);
    if let Some(holders) = holders {
        println!(
            "  {} times a connection that held back a message had to leave",
            holders.ended.load(Ordering::Relaxed)
        );
    }

    let started = watcher.begin();
    signal(process, "-STOP").await?;
    sleep(settings.stall).await;
    signal(process, "-CONT").await?;
    sleep(SETTLE).await;
    watcher.end(process, &format!("{} s without processor", settings.stall.as_secs()), started, &[]);
    still_there(&clients);

    let started = watcher.begin();
    join_all(clients.into_iter().map(Client::leave)).await;
    // The proxy waits a while for clients that don't tell that they leave
    sleep(Duration::from_secs(12)).await;
    watcher.end(process, "all leave", started, &[]);

    let started = watcher.begin();
    let (clients, times) = all_join(count, Duration::ZERO, &options).await;
    sleep(SETTLE).await;
    watcher.end(process, "all come back at once", started, &times);
    still_there(&clients);
    join_all(clients.into_iter().map(Client::leave)).await;
    Ok(())
}

/// Sends a player to the end, where other chunks are
pub fn other_dimension(place: Place, moves: i32) -> Vec<RawPacket> {
    let away = Place(place.0 + AWAY);
    let spawn_info = PlayerSpawnInfo {
        dimension: login::dimension("minecraft:the_end"),
        world_name: "minecraft:the_end".into(),
        game_mode: GameMode::Survival,
        previous_gamemode: None,
        is_flat: false,
        last_death_pos: None,
        portal_cooldown: 0,
        sea_level: 0,
    };
    vec![
        traffic::packet(ClientboundRespawnPacket { spawn_info, keep_metadata: true, keep_attribute_modifiers: true }),
        traffic::packet(ClientboundPlayerPositionPacket {
            id: 1 + moves,
            position: Vec3d { x: away.position(8.5), y: 65.0, z: 8.5 },
            delta_movement: Vec3d { x: 0.0, y: 0.0, z: 0.0 },
            y_rot: 0.0,
            x_rot: 0.0,
            relatives: PositionFlags::new(0),
        }),
        traffic::packet(ClientboundGameEventPacket { event: LEVEL_CHUNKS_LOAD_START, value: 0.0 }),
        traffic::packet(ClientboundSetChunkCacheCenterPacket { chunk_x: away.0, chunk_z: 0 }),
    ]
}

pub const fn away(place: Place) -> Place {
    Place(place.0 + AWAY)
}
