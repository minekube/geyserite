//! Many clients on a real server, to measure the proxy between them.
//!
//! `cargo run --release -p geyserite-test-harness --example swarm -- <address of the proxy>
//! <RCON address of the server> <RCON password> [players] [seconds] [--walk] [--raknet] [--nether] [--village]
//! [--together] [--tap <address> <server>]`
//!
//! Groups of 1 to 10 players are in places far apart from each other, as if they were on different
//! servers. They fly in creative mode, so that no wall is in their way. It says when everybody is
//! there and lets them play for the given time, which is when the proxy can be measured.

#![expect(clippy::print_stdout, clippy::unwrap_used, reason = "it is an example")]

mod tap;

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, NEWEST};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::sleep;

/// Blocks between two groups
const DISTANCE: i32 = 1000;
const HEIGHT: i32 = 120;
/// Between two joins
const PAUSE: Duration = Duration::from_millis(500);

#[tokio::main]
async fn main() -> Result<()> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut flag =
        |name: &str| arguments.iter().position(|it| it == name).map(|index| arguments.remove(index)).is_some();
    let walks = flag("--walk");
    let transport = if flag("--raknet") { Transport::RakNet } else { Transport::NetherNet };
    let (nether, village) = (flag("--nether"), flag("--village"));
    let together = flag("--together");
    let tapped = arguments
        .iter()
        .position(|it| it == "--tap")
        .map(|index| arguments.drain(index..index + 3).collect::<Vec<_>>());
    let tap = match &tapped {
        Some(tapped) => Some(tap::listen(tapped[1].parse()?, tapped[2].parse()?).await?),
        None => None,
    };
    let argument = |index: usize| arguments.get(index).with_context(|| format!("argument {} is missing", index + 1));
    let server: SocketAddr = argument(0)?.parse()?;
    let mut console = Console::log_in(argument(1)?, argument(2)?).await?;
    let count: usize = arguments.get(3).map_or(Ok(100), |it| it.parse())?;
    let seconds: u64 = arguments.get(4).map_or(Ok(30), |it| it.parse())?;
    let options = Options {
        server,
        transport,
        version: NEWEST,
        keeps: Keeps::Nothing,
        keeps_blocks: false,
        downloads_packs: false,
        is_original: false,
        answers_at_once: false,
    };

    console.run("defaultgamemode creative").await?;
    let dimension = if nether { "minecraft:the_nether" } else { "minecraft:overworld" };
    // Everybody starts from there
    let center = if village { console.village().await? } else { (0, 0) };
    let place = move |player| {
        // 10 rows of 10
        let (x, z) = if together { (player as i32 % 10, player as i32 / 10) } else { place(player) };
        (center.0 + x, center.1 + z)
    };
    let mut clients: Vec<Client> = Vec::new();
    let mut joins = Vec::new();
    for index in 0..count {
        // On a busy machine one can fail, which says nothing about the others
        let mut tries = 1;
        let client = loop {
            let start = Instant::now();
            match Client::join(Player::new(&format!("swarm{index}")), &options).await {
                Ok(client) => {
                    joins.push(start.elapsed());
                    break client;
                }
                Err(error) if tries < 5 => println!("swarm{index} tries again: {error:#}"),
                Err(error) => return Err(error),
            }
            tries += 1;
            sleep(Duration::from_secs(2)).await;
        };
        let (x, z) = place(index);
        console.run(&format!("gamemode creative swarm{index}")).await?;
        console.run(&format!("execute in {dimension} run tp swarm{index} {x} {HEIGHT} {z}")).await?;
        client
            .until_within(Duration::from_secs(60), "they are teleported", |state| {
                (state.feet().x - x as f32).abs() < 2.0
            })
            .await?;
        clients.push(client);
        // Joining at the same time is something else
        sleep(PAUSE).await;
    }
    joins.sort();
    println!("joining takes {:?} (median), {:?} (longest)", joins[joins.len() / 2], joins[joins.len() - 1]);
    sleep(Duration::from_secs(10)).await;
    for client in &clients {
        ensure!(!client.has_ended(), "{} lost the connection before everybody was there", client.name());
    }
    println!("everybody is there");

    let end = Instant::now() + Duration::from_secs(seconds);
    let machine = Machine::watch(end);
    let clients: Vec<_> = clients.into_iter().map(Arc::new).collect();
    let watching = walks.then(|| tokio::spawn(delays(clients.clone(), end, tap)));
    let mut tasks = Vec::new();
    for (index, client) in clients.into_iter().enumerate() {
        tasks.push(tokio::spawn(async move {
            let (x, z) = place(index);
            let (mut turns, mut walks_took) = (0, Vec::new());
            while walks && Instant::now() < end {
                // 20 blocks to one side and back
                turns += 1;
                let away = if turns % 2 == 0 { 0 } else { 20 };
                let start = Instant::now();
                let counts = || {
                    let state = client.state();
                    (state.ticks, state.teleports)
                };
                let before = counts();
                if client.walk_to((x + away) as f32, z as f32).await.is_err() {
                    ensure!(!client.has_ended(), "{} lost the connection", client.name());
                }
                let (ticks, teleports) = counts();
                walks_took.push(Walk {
                    took: start.elapsed(),
                    ticks: ticks - before.0,
                    teleports: teleports - before.1,
                });
            }
            sleep(end.saturating_duration_since(Instant::now())).await;
            ensure!(!client.has_ended(), "{} lost the connection", client.name());
            client.end().await;
            Ok(walks_took)
        }));
    }
    let mut walks_took = Vec::new();
    for task in tasks {
        walks_took.extend(task.await??);
    }
    report(walks_took);
    if let Some(watching) = watching {
        for (what, times) in watching.await? {
            show(what, times);
        }
    }
    machine.await?;
    Ok(())
}

/// 20 blocks, which are 100 inputs of the client and 5 s. The server isn't asked for anything, so a walk is
/// only slow if the client is, or if the server puts the player back.
struct Walk {
    took: Duration,
    ticks: u64,
    teleports: u64,
}

fn report(mut walks: Vec<Walk>) {
    walks.sort_by_key(|walk| walk.took);
    let Some(longest) = walks.last() else { return };
    let late: Vec<_> = walks.iter().filter(|walk| walk.took.as_secs_f32() > 7.0).collect();
    println!(
        "{} walks take {:?} (median), {:?} (longest), {} more than 7 s",
        walks.len(),
        walks[walks.len() / 2].took,
        longest.took,
        late.len()
    );
    let put_back = late.iter().filter(|walk| walk.teleports > 0).count();
    let slow_clients = late.iter().filter(|walk| (walk.ticks as f32) < walk.took.as_secs_f32() * 20.0 * 0.8).count();
    println!("of the late ones, the server put {put_back} back, and in {slow_clients} the client had less than 16 inputs a second");
}

/// How late players see where the others of their group are. Both ends are in this process, so it is the way from the
/// input of one client over the proxy, the server and the proxy again to the other client.
async fn delays(clients: Vec<Arc<Client>>, end: Instant, tap: Option<tap::Tap>) -> Vec<(&'static str, Vec<Duration>)> {
    let start = Instant::now();
    let pairs: Vec<_> = (1..clients.len())
        .filter(|index| {
            place(*index).0 / DISTANCE == place(index - 1).0 / DISTANCE
                && place(*index).1 / DISTANCE == place(index - 1).1 / DISTANCE
        })
        .collect();
    // Where the one who walks was, and what the other one saw last
    let mut paths = vec![(VecDeque::<(Instant, f32)>::new(), f32::NAN); clients.len()];
    let mut steps = vec![Vec::<(Instant, f32, f32)>::new(); clients.len()];
    let mut delays = Vec::new();
    while Instant::now() < end {
        sleep(Duration::from_millis(5)).await;
        for (client, steps) in clients.iter().zip(&mut steps) {
            let state = client.state();
            let Some(time) = state.last_tick else { continue };
            if steps.last().is_none_or(|(last, ..)| *last != time) {
                steps.push((time, state.position.x, state.position.z));
            }
        }
        for index in &pairs {
            let (path, seen) = &mut paths[*index];
            let (walks, watches) = (&clients[*index], &clients[index - 1]);
            if let Some((time, x, _)) = steps[*index].last() {
                if path.back().is_none_or(|(_, last)| last != x) {
                    path.push_back((*time, *x));
                }
            }
            let now = Instant::now();
            let Some(other) = watches.state().player(walks.name()).map(|player| player.position.x) else { continue };
            if other == *seen {
                continue;
            }
            *seen = other;
            // They walk back and forth, so it is the first time after the one before
            if let Some(first) = path.iter().position(|(_, x)| (x - other).abs() < 0.05) {
                path.drain(..first);
                delays.push(now - path[0].0);
            }
        }
    }
    let mut all = vec![("what others see is late by", delays)];
    if let Some(tap) = tap {
        let tap = tap.lock().unwrap();
        // The walks are slightly askew, so nobody is at exactly the same place twice within a few seconds
        let mut by_place = HashMap::<(i64, i64), Vec<Instant>>::new();
        let place = |x: f64, z: f64| ((x * 200.0).round() as i64, (z * 200.0).round() as i64);
        for (time, x, z) in steps.iter().flatten() {
            by_place.entry(place(f64::from(*x), f64::from(*z))).or_default().push(*time);
        }
        let (mut on_the_way, mut unknown) = (Vec::new(), 0);
        for (time, x, z) in tap.steps.iter().filter(|(time, ..)| *time > start + Duration::from_secs(1)) {
            let (x, z) = place(*x, *z);
            let near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)));
            let made = near.filter_map(|place| by_place.get(&place)).flatten().filter(|made| *made <= time).max();
            match made {
                Some(made) => on_the_way.push(*time - *made),
                None => unknown += 1,
            }
        }
        println!("{unknown} steps of the proxy were made by nobody");
        all.push(("  from the input of a client until the proxy sends it to the server", on_the_way));
        let answers = tap.answers.iter().filter(|(time, _)| *time > start).map(|(_, took)| *took);
        all.push(("  until the proxy answers a keep-alive of the server", answers.collect()));
    }
    all
}

fn show(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let Some(longest) = times.last() else { return println!("{what}: nothing measured") };
    let part = |share: usize| times[(times.len() - 1) * share / 1000];
    println!(
        "{what} {:?} (median), {:?} (90 %), {:?} (99 %), {:?} (99.9 %), {longest:?} (longest) of {}",
        part(500),
        part(900),
        part(990),
        part(999),
        times.len()
    );
}

/// Whether this process itself got its time. Without it, the rest says nothing about the proxy.
struct Machine;

impl Machine {
    fn watch(end: Instant) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let throttled = || {
                let file = std::fs::read_to_string("/sys/fs/cgroup/cpu.stat").unwrap_or_default();
                let line = file.lines().find_map(|line| line.strip_prefix("throttled_usec "));
                line.and_then(|number| number.parse::<u64>().ok()).unwrap_or(0)
            };
            let before = throttled();
            let mut late = Vec::new();
            while Instant::now() < end {
                let start = Instant::now();
                sleep(Duration::from_millis(10)).await;
                late.push(start.elapsed().saturating_sub(Duration::from_millis(10)));
            }
            show("a pause of 10 ms in this process is late by", late);
            println!("all threads of the container were throttled for {} ms together", (throttled() - before) / 1000);
        })
    }
}

/// Where a player is: the first one is alone, two are at the next place and so on
fn place(player: usize) -> (i32, i32) {
    let mut group = 0;
    let mut others = player;
    while others > group % 10 {
        others -= group % 10 + 1;
        group += 1;
    }
    let (x, z) = (group as i32 % 5, group as i32 / 5);
    (x * DISTANCE + others as i32, z * DISTANCE + others as i32)
}

/// The console of the server over RCON
struct Console(TcpStream);

impl Console {
    async fn log_in(address: &str, password: &str) -> Result<Self> {
        let mut console = Self(TcpStream::connect(address).await?);
        ensure!(console.exchange(3, password).await?.0 != -1, "the console does not take the password");
        Ok(console)
    }

    async fn run(&mut self, command: &str) -> Result<String> {
        Ok(self.exchange(2, command).await?.1)
    }

    /// Where the next village is
    async fn village(&mut self) -> Result<(i32, i32)> {
        let answer = self.run("locate structure #minecraft:village").await?;
        let position = answer.split_once('[').and_then(|(_, position)| position.split_once(']'));
        let numbers: Vec<i32> = position
            .map(|(position, _)| position.split(", ").filter_map(|number| number.parse().ok()).collect())
            .unwrap_or_default();
        ensure!(numbers.len() == 2, "the server knows no village: {answer}");
        Ok((numbers[0], numbers[1]))
    }

    async fn exchange(&mut self, kind: i32, body: &str) -> Result<(i32, String)> {
        let mut packet = Vec::new();
        packet.extend((body.len() as i32 + 10).to_le_bytes());
        packet.extend(1i32.to_le_bytes());
        packet.extend(kind.to_le_bytes());
        packet.extend(body.as_bytes());
        packet.extend([0, 0]);
        self.0.write_all(&packet).await?;
        let length = self.0.read_i32_le().await?;
        ensure!((10..=8192).contains(&length), "the console sends an answer of {length} bytes");
        let mut answer = vec![0; length as usize];
        self.0.read_exact(&mut answer).await?;
        let id = i32::from_le_bytes([answer[0], answer[1], answer[2], answer[3]]);
        Ok((id, String::from_utf8_lossy(&answer[8..length as usize - 2]).into_owned()))
    }
}
