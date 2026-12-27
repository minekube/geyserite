//! Many players whose lines are slow, on servers that send their chunks as the real ones do. Measures the memory of the
//! proxy, what the clients got, and whether everything else goes on. Needs no Docker:
//!
//! ```sh
//! GEYSERITE_BIN=<the proxy> KIND=Paper PLAYERS=100 MEMORY=64m \
//!     cargo test -p geyserite-test-harness --test slow_lines -- --ignored --nocapture
//! ```
//!
//! | Setting | Default | |
//! |---|---|---|
//! | `KIND` | `Paper` | or `Vanilla`, which waits for the answers to its batches, or `Hostile`, which sends all at once |
//! | `PLAYERS` | 10 | |
//! | `MEMORY` | `64m` | `GEYSER_MEMORY_LIMIT` of the proxy, `none` for no limit |
//! | `SPEED` | 100000 | bytes a second to each client, once everybody has joined |
//! | `SLOW_START` | 0 | 1 if the lines are slow from the start. Otherwise they get slow once everybody has joined, which is harder for RakNet |
//! | `SECONDS` | 60 | |
//! | `TELEPORT` | 0 | so often everybody is teleported far away, spread over the time |
//! | `NOISE` | 200 | how much of a chunk can't be compressed, see `change_blocks` |
//! | `SAME_PLACE` | 0 | 1 if everybody sees the same chunks |
//! | `DISTANCE` | 10 | the view distance |

mod server;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, NEWEST};
use geyserite_test_harness::process::is_original;
use geyserite_test_harness::{proxy_binary, Geyserite};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio::time::{sleep, sleep_until, Instant};

use server::Server;

/// The proxy shows here where its memory is
const PROFILES: u16 = 19555;

fn setting(name: &str, usual: usize) -> usize {
    std::env::var(name).map_or(usual, |value| value.parse().unwrap_or_else(|_| panic!("{name} is no number")))
}

fn text_setting(name: &str, usual: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| usual.to_owned())
}

/// How many datagrams got through all lines, and how many did not
static THROUGH: AtomicUsize = AtomicUsize::new(0);
static DROPPED: AtomicUsize = AtomicUsize::new(0);

/// A line to the proxy that carries so many bytes a second to the client. It drops what comes too fast, with room for 24
/// datagrams. The other direction is never slow.
async fn line(proxy: SocketAddr, speed: Arc<AtomicUsize>) -> Result<SocketAddr> {
    let near = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    let far = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    far.connect(proxy).await?;
    let address = near.local_addr()?;
    let client = Arc::new(OnceLock::new());
    let (waiting, mut next) = mpsc::channel::<Vec<u8>>(24);
    let (from, to, who) = (near.clone(), far.clone(), client.clone());
    tokio::spawn(async move {
        let mut data = [0; 2048];
        while let Ok((size, sender)) = from.recv_from(&mut data).await {
            who.get_or_init(|| sender);
            let _ = to.send(&data[..size]).await;
        }
    });
    tokio::spawn(async move {
        let mut data = [0; 2048];
        while let Ok(size) = far.recv(&mut data).await {
            let is_through = waiting.try_send(data[..size].to_vec()).is_ok();
            if is_through { &THROUGH } else { &DROPPED }.fetch_add(1, Ordering::Relaxed);
        }
    });
    tokio::spawn(async move {
        let mut free = Instant::now();
        while let Some(data) = next.recv().await {
            let time = data.len() as f64 / speed.load(Ordering::Relaxed) as f64;
            free = free.max(Instant::now()) + Duration::try_from_secs_f64(time).expect("the speed isn't 0");
            sleep_until(free).await;
            if let Some(client) = client.get() {
                let _ = near.send_to(&data, client).await;
            }
        }
    });
    Ok(address)
}

/// A page of the profiles, only its content
async fn profile(path: &str) -> Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", PROFILES)).await?;
    stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    let (head, content) = answer.split_once("\r\n\r\n").context("no answer")?;
    ensure!(head.starts_with("HTTP/1.1 200 "), "{path}: {answer}");
    Ok(content.to_owned())
}

/// The least and the most of all clients
fn range(clients: &[Client], count: impl Fn(&Client) -> usize) -> String {
    let counts: Vec<_> = clients.iter().map(count).collect();
    format!("{} to {}", counts.iter().min().unwrap_or(&0), counts.iter().max().unwrap_or(&0))
}

/// The chunks of the place where the player is
fn chunks(client: &Client) -> usize {
    let state = client.state();
    let x = (state.feet().x / 16.0).floor() as i32;
    state.chunks.keys().filter(|(chunk, _)| (chunk - x).abs() <= 2 * server::distance()).count()
}

fn chat_messages(client: &Client) -> usize {
    client.state().received.iter().filter(|(name, _)| name.starts_with("Text")).map(|(_, count)| count).sum()
}

/// If the test itself doesn't get on, connections end because of it
fn watch_stalls() -> Arc<AtomicUsize> {
    let longest = Arc::<AtomicUsize>::default();
    let stalls = longest.clone();
    tokio::spawn(async move {
        loop {
            let start = Instant::now();
            sleep(Duration::from_millis(20)).await;
            stalls.fetch_max(start.elapsed().as_millis() as usize, Ordering::Relaxed);
        }
    });
    longest
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures, and takes minutes"]
async fn slow_lines() -> Result<()> {
    let kind = text_setting("KIND", "Paper");
    ensure!(["Paper", "Vanilla", "Hostile"].contains(&&kind[..]), "{kind} is no kind of server");
    let (players, seconds, teleports) = (setting("PLAYERS", 10), setting("SECONDS", 60), setting("TELEPORT", 0));
    let memory = text_setting("MEMORY", "64m");
    println!("{kind}, {players} players, {} bytes a second, memory limit {memory}", setting("SPEED", 100_000));
    let (chunks_each, size) = server::describe_chunks()?;
    println!("{chunks_each} chunks for each player, {size} bytes each from the server, without light");
    let server = Server::start().await?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("slow-lines");
    let port = PROFILES.to_string();
    let variables =
        [("GEYSER_MEMORY_LIMIT", &memory[..]), ("GEYSER_OOM_SCORE_ADJ", "1000"), ("GEYSER_PROFILING_PORT", &port)];
    let mut proxy = Geyserite::start_with(&proxy_binary()?, &directory, server.address.port(), &variables).await?;

    let slow = setting("SPEED", 100_000);
    let speed = Arc::new(AtomicUsize::new(if setting("SLOW_START", 0) == 1 { slow } else { 10_000_000 }));
    let stalls = watch_stalls();
    let mut clients = Vec::new();
    for index in 0..players {
        let server = line(proxy.address, speed.clone()).await?;
        let options = Options {
            server,
            transport: Transport::RakNet,
            version: NEWEST,
            keeps: Keeps::Nothing,
            keeps_blocks: false,
            downloads_packs: false,
            is_original: is_original(),
            answers_at_once: false,
        };
        clients.push(Client::join(Player::new(&format!("{kind}{index}")), &options).await?);
    }
    sleep(Duration::from_secs(5)).await;
    let near = clients.iter().map(chunks).max().unwrap_or_default();
    println!("{:.0} MiB with everybody there, and {near} chunks each", proxy.memory().await?);

    while server.counts.ready.load(Ordering::Relaxed) < players {
        sleep(Duration::from_millis(100)).await;
    }
    speed.store(slow, Ordering::Relaxed);
    server.place.send_replace(1);
    let start = Instant::now();
    let mut most = 0.0f64;
    let mut waited = 0;
    for second in 1..=seconds {
        sleep_until(start + Duration::from_secs(second as u64)).await;
        ensure!(proxy.is_running()?, "the proxy does not run anymore");
        most = most.max(proxy.memory().await?);
        if teleports > 0 && second.is_multiple_of(seconds / (teleports + 1)) && second < seconds {
            println!("{second} s: everybody is teleported");
            server.place.send_modify(|place| *place += 1);
        }
        if !second.is_multiple_of(5) {
            continue;
        }
        let counts = &server.counts;
        let answer = counts.latest_answer.swap(0, Ordering::Relaxed);
        waited = waited.max(answer);
        println!(
            "{second} s: {most:.0} MiB at most, {} gone, {} kicked, keep alive answered after {answer} ms, chat {} of {second}, \
             chunks {} of {}, {} sent by the server, datagrams {} through {} dropped, the test waited {} ms",
            clients.iter().filter(|client| client.has_ended()).count(),
            counts.kicked.load(Ordering::Relaxed),
            range(&clients, |client| chat_messages(client).saturating_sub(5)),
            range(&clients, chunks),
            chunks_each,
            counts.chunks.load(Ordering::Relaxed),
            THROUGH.swap(0, Ordering::Relaxed),
            DROPPED.swap(0, Ordering::Relaxed),
            stalls.swap(0, Ordering::Relaxed),
        );
        most = 0.0;
        if second.is_multiple_of(15) {
            let statistics = profile("/stats").await?;
            for line in statistics
                .lines()
                .filter(|line| ["chunks", "aiting", "llocated", "limit"].iter().any(|word| line.contains(word)))
            {
                println!("    {}", line.trim());
            }
        }
        if second == 15 || second == seconds / 5 * 5 {
            let file = directory.join(format!("heap-{second}.txt"));
            std::fs::write(&file, profile("/heap.txt").await?)?;
            println!("    the heap is in {}", file.display());
        }
    }

    let full = proxy.log_since(0).iter().any(|line| line.contains("full, so more of it stays in memory"));
    let gone = clients.iter().filter(|client| client.has_ended()).count();
    // Whoever still has only what they got before the line became slow
    let without =
        clients.iter().filter(|client| !client.has_ended() && teleports == 0 && chunks(client) <= near).count();
    let reasons: Vec<_> = clients.iter().filter_map(|client| client.state().ended.clone()).take(3).collect();
    println!(
        "| {kind} | {players} | {:.0} MiB | {gone} | {without} | {waited} ms | {} |",
        proxy.peak_memory()?,
        if full { "full" } else { "not full" }
    );
    println!("Kind, players, peak, gone, without new chunks, longest keep alive answer, file. {reasons:?}");
    proxy.save_log(&directory.join("proxy.log"))?;
    // Or a broken scene would look like a good one
    ensure!(without < players, "nobody got a chunk from the slow line");
    Ok(())
}
