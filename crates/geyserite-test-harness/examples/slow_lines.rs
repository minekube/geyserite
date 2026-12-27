//! Many clients with slow lines on a real server, who are all sent somewhere else at once.
//!
//! `cargo run --release -p geyserite-test-harness --example slow_lines -- <address of the proxy> <its process id>
//! <RCON address of the server> <RCON password> [players] [bytes per second, 0 only visits all places]
//! [seconds between the teleports] [number of the first player]
//! [milliseconds each way]`
//!
//! The server needs a command `slow one <round> <player>` and `slow all <round>` that teleports them. It prints a
//! line every second: the memory of the proxy, what the kernel keeps for its connections, the chunks of the clients.

#![expect(clippy::print_stdout, clippy::unwrap_used, reason = "it is an example")]

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, NEWEST};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::{sleep, Instant};

const FAST: usize = 10_000_000;
const ROUNDS: usize = 3;
/// Paper sends 329 chunks with a view distance of 10
const ALL_CHUNKS: usize = 320;

/// Datagrams that got through all lines, and that did not
static LINES: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

#[tokio::main]
async fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let argument = |index: usize| arguments.get(index).with_context(|| format!("argument {} is missing", index + 1));
    let proxy: SocketAddr = argument(0)?.parse()?;
    let process: u32 = argument(1)?.parse()?;
    let mut console = Console::log_in(argument(2)?, argument(3)?).await?;
    let count: usize = arguments.get(4).map_or(Ok(20), |it| it.parse())?;
    let slow: usize = arguments.get(5).map_or(Ok(100_000), |it| it.parse())?;

    let pause = Duration::from_secs(arguments.get(6).map_or(Ok(75), |it| it.parse())?);

    let first: usize = arguments.get(7).map_or(Ok(0), |it| it.parse())?;
    let speed = Arc::new(AtomicUsize::new(FAST));
    let delay = Duration::from_millis(arguments.get(8).map_or(Ok(0), |it| it.parse())?);
    let mut clients = Vec::new();
    for index in first..first + count {
        let server = line(proxy, speed.clone(), delay).await?;
        let options = Options {
            server,
            transport: Transport::RakNet,
            version: NEWEST,
            keeps: Keeps::Nothing,
            keeps_blocks: false,
            downloads_packs: false,
            is_original: false,
            answers_at_once: false,
        };
        let name = format!("slow{index}");
        clients.push(Client::join(Player::new(&name), &options).await?);
        console.run(&format!("slow one 0 {name}")).await?;
        sleep(Duration::from_millis(300)).await;
    }
    println!("{count} joined");
    let began = Instant::now();
    if slow == 0 {
        for round in 0..=ROUNDS {
            console.run(&format!("slow all {round}")).await?;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(1500) && new_chunks(&clients, round)[0] < ALL_CHUNKS {
                sleep(Duration::from_secs(1)).await;
            }
            // Until everything around is generated as well
            sleep(Duration::from_secs(10)).await;
            println!(
                "round {round} visited after {:.0} s, {}",
                start.elapsed().as_secs_f32(),
                chunks_of(&clients, round)
            );
        }
        return Ok(());
    }

    sleep(Duration::from_secs(20)).await;
    println!("seconds round rss anon file tcp_received tcp_sent udp_sent gone chunks datagrams dropped");
    speed.store(slow, Ordering::Relaxed);
    LINES.iter().for_each(|it| it.store(0, Ordering::Relaxed));
    report(process, began, 0, &clients).await?;
    for round in 1..=ROUNDS {
        console.run(&format!("slow all {round}")).await?;
        let start = Instant::now();
        while start.elapsed() < pause {
            report(process, began, round, &clients).await?;
            sleep(Duration::from_secs(1)).await;
        }
    }
    // What is left once everybody has everything
    for _ in 0..60 {
        report(process, began, ROUNDS + 1, &clients).await?;
        sleep(Duration::from_secs(1)).await;
    }
    for client in &clients {
        let ended = client.state().ended.clone();
        if let Some(reason) = ended {
            println!("GONE {} {reason}", client.name());
        }
    }
    let without = new_chunks(&clients, ROUNDS).into_iter().filter(|it| *it < ALL_CHUNKS).count();
    println!("{without} of {count} do not have all chunks at the end, {}", chunks_of(&clients, ROUNDS));
    Ok(())
}

/// How many chunks around the place of the round each client has, the least first
fn new_chunks(clients: &[Client], round: usize) -> Vec<usize> {
    let count = |client: &Client| {
        let player: usize = client.name().trim_start_matches("slow").parse().unwrap_or(0);
        // As the command of the server places them
        let (x, z) = ((player % 10 * 1000) as i32 >> 4, (player / 10 * 1000 + round * 20000) as i32 >> 4);
        client.state().chunks.keys().filter(|(at_x, at_z)| (at_x - x).abs().max((at_z - z).abs()) <= 12).count()
    };
    let mut chunks: Vec<_> = clients.iter().map(count).collect();
    chunks.sort();
    chunks
}

fn chunks_of(clients: &[Client], round: usize) -> String {
    let chunks = new_chunks(clients, round);
    format!("{}/{}/{}", chunks[0], chunks[chunks.len() / 2], chunks[chunks.len() - 1])
}

async fn report(process: u32, began: Instant, round: usize, clients: &[Client]) -> Result<()> {
    let status =
        std::fs::read_to_string(format!("/proc/{process}/status")).context("the proxy does not run anymore")?;
    let mebibytes = |name: &str| -> u64 {
        let line = status.lines().find_map(|line| line.strip_prefix(name)).unwrap_or_default();
        line.trim().trim_end_matches(" kB").trim().parse::<u64>().unwrap_or(0) / 1024
    };
    let [received, sent, udp] = sockets(process).await?;
    let gone = clients.iter().filter(|it| it.has_ended()).count();
    println!(
        "{:.0} {round} {} {} {} {received} {sent} {udp} {gone} {} {} {}",
        began.elapsed().as_secs_f32(),
        mebibytes("VmRSS:"),
        mebibytes("RssAnon:"),
        mebibytes("RssFile:"),
        chunks_of(clients, round.min(ROUNDS)),
        LINES[0].swap(0, Ordering::Relaxed),
        LINES[1].swap(0, Ordering::Relaxed),
    );
    Ok(())
}

/// The KiB that the kernel keeps for the proxy: received and sent over TCP, and sent over UDP
async fn sockets(process: u32) -> Result<[usize; 3]> {
    let mut sums = [0; 3];
    for (arguments, is_tcp) in [("-tmnp", true), ("-umnp", false)] {
        let output = tokio::process::Command::new("ss").args(["-H", arguments]).output().await?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let lines: Vec<_> = text.lines().collect();
        for pair in lines.windows(2).filter(|pair| pair[0].contains(&format!("pid={process},"))) {
            let Some(memory) = pair[1].split("skmem:(").nth(1) else { continue };
            for part in memory.split([',', ')']) {
                let number =
                    |prefix: &str| part.strip_prefix(prefix).and_then(|it| it.parse::<usize>().ok()).unwrap_or(0);
                if is_tcp {
                    sums[0] += number("r");
                    sums[1] += number("w");
                } else {
                    sums[2] += number("w");
                }
            }
        }
    }
    Ok(sums.map(|bytes| bytes / 1024))
}

/// A line to the proxy that carries so many bytes a second to the client, and drops what comes too fast
async fn line(proxy: SocketAddr, speed: Arc<AtomicUsize>, delay: Duration) -> Result<SocketAddr> {
    let near = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    let far = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    far.connect(proxy).await?;
    let address = near.local_addr()?;
    let client = Arc::new(OnceLock::new());
    let (waiting, mut next) = tokio::sync::mpsc::channel::<Vec<u8>>(24);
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
    tokio::spawn(async move {
        let mut data = [0; 2048];
        while let Ok(size) = far.recv(&mut data).await {
            let is_dropped = waiting.try_send(data[..size].to_vec()).is_err();
            LINES[usize::from(is_dropped)].fetch_add(1, Ordering::Relaxed);
        }
    });
    tokio::spawn(async move {
        let mut free = Instant::now();
        while let Some(data) = next.recv().await {
            let takes = data.len() as f64 / speed.load(Ordering::Relaxed) as f64;
            free = free.max(Instant::now()) + Duration::try_from_secs_f64(takes).unwrap();
            tokio::time::sleep_until(free).await;
            let (near, client) = (near.clone(), client.clone());
            tokio::spawn(async move {
                sleep(delay).await;
                if let Some(client) = client.get() {
                    let _ = near.send_to(&data, client).await;
                }
            });
        }
    });
    Ok(address)
}

/// The console of the server over RCON
struct Console(TcpStream);

impl Console {
    async fn log_in(address: &str, password: &str) -> Result<Self> {
        let mut console = Self(TcpStream::connect(address).await?);
        ensure!(console.exchange(3, password).await?.0 != -1, "the console does not take the password");
        Ok(console)
    }

    async fn run(&mut self, command: &str) -> Result<()> {
        let answer = self.exchange(2, command).await?.1;
        ensure!(answer.contains("done"), "the server answers \"{answer}\" to \"{command}\"");
        Ok(())
    }

    async fn exchange(&mut self, kind: i32, body: &str) -> Result<(i32, String)> {
        let mut packet = Vec::new();
        packet.extend((body.len() as i32 + 10).to_le_bytes());
        packet.extend(1i32.to_le_bytes());
        packet.extend(kind.to_le_bytes());
        packet.extend(body.as_bytes());
        packet.extend([0, 0]);
        self.0.write_all(&packet).await?;
        let length = usize::try_from(self.0.read_i32_le().await?)?;
        ensure!((10..=8192).contains(&length), "the console sends an answer of {length} bytes");
        let mut answer = vec![0; length];
        self.0.read_exact(&mut answer).await?;
        let id = i32::from_le_bytes([answer[0], answer[1], answer[2], answer[3]]);
        Ok((id, String::from_utf8_lossy(&answer[8..length - 2]).into_owned()))
    }
}
