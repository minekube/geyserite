//! How long a player with a slow line waits for the chunks of a new place, with RakNet alone.
//!
//! `cargo run --release -p rak-rs --example slow_line`
//!
//! The line is fast at first and then only carries 100 KB a second. What doesn't fit into its queue is dropped.

#![expect(clippy::print_stdout, clippy::unwrap_used, reason = "it is an example")]

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use rak_rs::{Client, Listener, ListenerConfig, Reliability, ServerHandler};
use tokio::net::UdpSocket;
use tokio::time::{sleep, sleep_until, timeout, Instant};

const SPEED: usize = 100_000;
const MESSAGE: usize = 5_000;
const MESSAGES: usize = 500;
const PATIENCE: Duration = Duration::from_secs(120);

struct Quiet;

impl ServerHandler for Quiet {
    fn ping(&self, _: u64, _: SocketAddr) -> String {
        "MCPE;test".to_owned()
    }
}

#[derive(Default)]
struct Counts {
    through: AtomicUsize,
    dropped: AtomicUsize,
}

#[tokio::main]
async fn main() {
    println!("delay each way, queue: useful share of the line, messages, seconds");
    let mut runs = tokio::task::JoinSet::new();
    for (delay, queue, starts_fast) in [
        (0, 24, true),
        (0, 24, false),
        (10, 24, true),
        (25, 24, true),
        (50, 24, true),
        (100, 24, true),
        (25, 100, true),
        (50, 100, true),
    ] {
        for round in 0..4 {
            runs.spawn(async move { (delay, queue, starts_fast, round, play(delay, queue, starts_fast).await) });
        }
    }
    let mut results = runs.join_all().await;
    results.sort();
    for (delay, queue, starts_fast, _, result) in results {
        println!(
            "{delay} ms, {queue}, {}: {result}",
            if starts_fast { "fast at first" } else { "slow from the start" }
        );
    }
}

async fn play(delay: u64, queue: usize, starts_fast: bool) -> String {
    let config = ListenerConfig { packet_limit: 0, ..Default::default() };
    let mut listener = Listener::bind((Ipv4Addr::LOCALHOST, 0).into(), config, Quiet).await.unwrap();
    let speed = Arc::new(AtomicUsize::new(if starts_fast { 10_000_000 } else { SPEED }));
    let counts = Arc::new(Counts::default());
    let line = line(listener.address(), speed.clone(), counts.clone(), Duration::from_millis(delay), queue).await;
    let client = Client::default().connect(line).await.unwrap();
    let server = listener.accept().await.unwrap();
    let message = Bytes::from([vec![0xfe], vec![7; MESSAGE - 1]].concat());
    if starts_fast {
        for _ in 0..200 {
            server.send(message.clone(), Reliability::ReliableOrdered).unwrap();
        }
        for _ in 0..200 {
            client.recv().await.unwrap();
        }
        sleep(Duration::from_secs(1)).await;
    }
    speed.store(SPEED, Ordering::Relaxed);
    // Somebody stands around: only small packets, which arrive at once
    let quiet = Duration::from_secs(std::env::var("QUIET").ok().and_then(|it| it.parse().ok()).unwrap_or(15));
    let started = Instant::now();
    while started.elapsed() < quiet {
        server.send(Bytes::from_static(&[0xfe, 1, 2, 3, 4, 5, 6, 7, 8, 9]), Reliability::ReliableOrdered).unwrap();
        client.recv().await.unwrap();
        sleep(Duration::from_millis(50)).await;
    }
    counts.through.store(0, Ordering::Relaxed);
    counts.dropped.store(0, Ordering::Relaxed);
    let started = Instant::now();
    for _ in 0..MESSAGES {
        server.send(message.clone(), Reliability::ReliableOrdered).unwrap();
    }
    let mut received = 0;
    let _ = timeout(PATIENCE, async {
        while received < MESSAGES && client.recv().await.is_some() {
            received += 1;
        }
    })
    .await;
    let through = counts.through.load(Ordering::Relaxed);
    format!(
        "{:3} %, {received:3} of {MESSAGES}, {:3.0} s, {through} bytes through, {} datagrams dropped, ping {:?}",
        received * MESSAGE * 100 / through.max(1),
        started.elapsed().as_secs_f32(),
        counts.dropped.load(Ordering::Relaxed),
        server.ping(),
    )
}

/// Carries datagrams to the client at this speed after a delay. The other way there is only the delay.
async fn line(
    server: SocketAddr,
    speed: Arc<AtomicUsize>,
    counts: Arc<Counts>,
    delay: Duration,
    queue: usize,
) -> SocketAddr {
    let near = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let far = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    far.connect(server).await.unwrap();
    let address = near.local_addr().unwrap();
    let client = Arc::new(OnceLock::new());
    let (waiting, mut next) = tokio::sync::mpsc::channel::<Vec<u8>>(queue);
    let (from, to, who) = (near.clone(), far.clone(), client.clone());
    tokio::spawn(async move {
        let mut data = [0; 2048];
        while let Ok((size, sender)) = from.recv_from(&mut data).await {
            who.get_or_init(|| sender);
            let (to, data) = (to.clone(), data[..size].to_vec());
            tokio::spawn(async move {
                sleep(delay).await;
                let _ = to.send(&data).await;
            });
        }
    });
    let count = counts.clone();
    tokio::spawn(async move {
        let mut data = [0; 2048];
        while let Ok(size) = far.recv(&mut data).await {
            if waiting.try_send(data[..size].to_vec()).is_err() {
                count.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    tokio::spawn(async move {
        let mut free = Instant::now();
        while let Some(data) = next.recv().await {
            free = free.max(Instant::now())
                + Duration::try_from_secs_f64(data.len() as f64 / speed.load(Ordering::Relaxed) as f64).unwrap();
            sleep_until(free).await;
            counts.through.fetch_add(data.len(), Ordering::Relaxed);
            let (near, client) = (near.clone(), client.clone());
            tokio::spawn(async move {
                sleep(delay).await;
                if let Some(client) = client.get() {
                    let _ = near.send_to(&data, client).await;
                }
            });
        }
    });
    address
}
