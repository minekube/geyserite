//! What happens to the proxy and to the others when clients and servers misbehave. Needs no Docker:
//! `cargo test -p geyserite-test-harness --test hostile`
//!
//! The proxy ends itself if its threads wait for each other for ever, and has to forget everybody who left.

#![expect(clippy::print_stderr, reason = "it is a test")]

mod server;

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::*;
use bytes::{Bytes, BytesMut};
use futures::future::join_all;
use geyserite_test_harness::client::{Client, Keeps, LostClient, Options, Player, Transport, NEWEST};
use geyserite_test_harness::{proxy_binary_with_deadlock_detection, Geyserite};

use rand::Rng;
use tokio::time::{sleep, timeout, Instant};

use server::Server;

struct Hostile {
    server: Server,
    proxy: Geyserite,
    log: PathBuf,
}

impl Drop for Hostile {
    fn drop(&mut self) {
        let _ = self.proxy.save_log(&self.log);
        // The test may only know that somebody couldn't join
        if let Some(deadlocks) = self.proxy.deadlocks() {
            eprintln!("{deadlocks}");
        }
    }
}

impl Hostile {
    async fn start(name: &str) -> Result<Self> {
        Self::start_with(name, "none").await
    }

    async fn start_with(name: &str, memory_limit: &str) -> Result<Self> {
        let server = Server::start().await?;
        let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hostile-{name}"));
        let variables = [("GEYSER_MEMORY_LIMIT", memory_limit), ("GEYSER_OOM_SCORE_ADJ", "1000")];
        let binary = proxy_binary_with_deadlock_detection()?;
        let proxy = Geyserite::start_with(&binary, &directory, server.address.port(), &variables).await?;
        Ok(Self { server, proxy, log: directory.join("proxy.log") })
    }

    fn options(&self) -> Options {
        Options {
            server: self.proxy.address,
            transport: Transport::RakNet,
            version: NEWEST,
            keeps: Keeps::AllButChunks,
            keeps_blocks: true,
            downloads_packs: false,
            is_original: false,
            answers_at_once: false,
        }
    }

    /// The files that are open once the downloads after the start don't add connections anymore
    async fn settled_files(&self) -> Result<usize> {
        let deadline = Instant::now() + Duration::from_secs(60);
        let (mut files, mut since) = (self.proxy.open_files()?, Instant::now());
        while since.elapsed() < Duration::from_secs(5) {
            ensure!(Instant::now() < deadline, "the number of open files keeps changing, now {files}");
            sleep(Duration::from_millis(500)).await;
            let now = self.proxy.open_files()?;
            if now != files {
                (files, since) = (now, Instant::now());
            }
        }
        Ok(files)
    }

    /// Nothing of those who left may stay, and whoever is still here must not have noticed them.
    async fn check(&mut self, online: usize, other: &Client) -> Result<()> {
        self.proxy.ensure_running()?;
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.server.online() != online {
            ensure!(Instant::now() < deadline, "{} players are still online", self.server.online());
            sleep(Duration::from_millis(100)).await;
        }
        ensure!(!other.has_ended(), "the other player was sent away");
        let x = if other.state().feet().x > 9.0 { 8.5 } else { 10.5 };
        other.walk_to(x, 8.5).await?;
        let panics: Vec<_> = self.proxy.log_since(0).into_iter().filter(|line| line.contains("panicked at")).collect();
        ensure!(panics.is_empty(), "{}", panics.join("\n"));
        self.proxy.only_has(online).await
    }

    /// The same for the end of a test, where the other player leaves too.
    async fn check_and_leave(&mut self, other: Client) -> Result<()> {
        self.check(1, &other).await?;
        other.leave().await;
        self.proxy.only_has(0).await?;
        self.proxy.ensure_running()
    }

    /// Whether the files and connections of everybody who left are closed again
    async fn check_files(&self, before: usize) -> Result<()> {
        // On Windows threads count as well, and the runtime keeps them until they had nothing to do for 10 seconds
        let deadline = Instant::now() + Duration::from_secs(if cfg!(windows) { 30 } else { 0 });
        let mut left = self.proxy.open_files()?;
        while left > before && Instant::now() < deadline {
            sleep(Duration::from_millis(500)).await;
            left = self.proxy.open_files()?;
        }
        ensure!(left <= before, "{left} files are open and before it were {before}");
        Ok(())
    }

    /// A connection of somebody who is not logged in yet
    async fn connect(&self) -> Result<Connection> {
        let started = Instant::now();
        let connection = Connection::connect_raknet(self.proxy.address).await;
        let connection = connection.with_context(|| format!("no connection after {:?}", started.elapsed()))?;
        connection.set_protocol_version(NEWEST.protocol);
        Ok(connection)
    }

    async fn join(&self, name: &str) -> Result<Client> {
        Client::join(Player::new(name), &self.options()).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn servers_that_misbehave() -> Result<()> {
    let mut hostile = Hostile::start("servers").await?;
    let other = hostile.join("Alex").await?;
    let files = hostile.settled_files().await?;
    let names: Vec<String> = ["Hang", "Close", "Kick", "Garbage", "Nonsense"]
        .iter()
        .flat_map(|what| ["Login", "Config", "Game"].map(|state| format!("{what}{state}")))
        .collect();
    let started = Instant::now();
    let endings = join_all(names.iter().map(|name| async {
        // Either the player isn't in the game yet, or loses it soon
        match hostile.join(name).await {
            Ok(client) => {
                let gone = timeout(Duration::from_secs(45), async {
                    while !client.has_ended() {
                        sleep(Duration::from_millis(100)).await;
                    }
                });
                match gone.await {
                    Ok(()) => format!("{:?}", client.state().ended),
                    Err(_) => {
                        client.leave().await;
                        "nothing".to_owned()
                    }
                }
            }
            Err(error) => format!("{error:#}"),
        }
    }))
    .await;
    for (name, ending) in names.iter().zip(&endings) {
        println!("{name}: {}", ending.chars().take(300).collect::<String>());
        let expected: &[&str] = match name {
            _ if name.starts_with("Kick") => &["Go away"],
            _ if name.starts_with("Close") => {
                // The last one is what Windows says for "Connection reset"
                &["End of stream", "Disconnected", "Connection reset", "(os error 10054)"]
            }
            // The proxy waits as long as the player, so either can give up first
            _ if name.starts_with("Hang") => &["Timed out", "but not after"],
            _ => &["the server said"],
        };
        ensure!(expected.iter().any(|text| ending.contains(text)), "{name} ended with {ending}");
    }
    println!("after {:?}, {} lines in the log", started.elapsed(), hostile.proxy.log_length());
    // A server that hangs doesn't notice that they left, but the proxy has closed the connections
    sleep(Duration::from_secs(10)).await;
    hostile.check_files(files).await?;
    hostile.check_and_leave(other).await
}

/// What a client sends until it is gone
async fn until(connection: &Connection, player: &Player, phase: usize) -> Result<()> {
    let protocol_version = NEWEST.protocol;
    if phase >= 1 {
        connection.send(&RequestNetworkSettingsPacket { protocol_version }).await?;
        connection.recv().await?;
        connection.enable_compression(512, 1);
    }
    if phase >= 2 {
        connection.send(&player.login_packet(NEWEST)?).await?;
        let handshake = connection.recv().await?;
        let mut handshake = handshake[0].1.clone();
        let handshake = ServerToClientHandshakePacket::deserialize(&mut handshake, protocol_version)?;
        connection.enable_encryption(player.encryption_key(&handshake.jwt)?)?;
    }
    if phase >= 3 {
        connection.send(&ClientToServerHandshakePacket {}).await?;
        for response in
            [ResourcePackResponse::HaveAllPacks, ResourcePackResponse::Completed].into_iter().take(phase - 2)
        {
            connection.send(&ResourcePackClientResponsePacket { response, pack_ids: Vec::new() }).await?;
        }
    }
    Ok(())
}

/// Players whose computers are suddenly gone, in every phase of a login and in the game
async fn vanish(hostile: &Hostile, rounds: std::ops::Range<usize>) -> Result<()> {
    for round in rounds.clone() {
        // Their sockets are gone at once with the runtime, so nobody says goodbye
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
        for (index, phase) in (0..60).map(|index| (index, index % 5)) {
            let address = hostile.proxy.address;
            runtime.spawn(async move {
                let connection = Connection::connect_raknet(address).await.ok()?;
                connection.set_protocol_version(NEWEST.protocol);
                until(&connection, &Player::new(&format!("Lost{round}x{index}")), phase).await.ok()?;
                sleep(Duration::from_secs(600)).await;
                Some(())
            });
        }
        sleep(Duration::from_secs(3)).await;
        runtime.shutdown_background();
    }
    let lost = LostClient::join(Player::new(&format!("LostInGame{}", rounds.start)), &hostile.options()).await?;
    lost.vanish();
    sleep(Duration::from_secs(15)).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn clients_that_vanish_or_say_nothing() -> Result<()> {
    let mut hostile = Hostile::start("vanish").await?;
    let other = hostile.join("Alex").await?;
    if cfg!(windows) {
        // Windows opens a few things of its own when this happens for the first time, and keeps them
        vanish(&hostile, 0..1).await?;
        hostile.check(1, &other).await?;
    }
    let files = hostile.settled_files().await?;
    vanish(&hostile, 1..5).await?;
    hostile.check(1, &other).await?;
    hostile.check_files(files).await?;
    hostile.check_and_leave(other).await
}

fn nonsense(id: u32, length: usize) -> Bytes {
    use bedrock_protocol_rs::types::VarIntWrite;

    let mut packet = BytesMut::new();
    packet.write_unsigned_var_int(id);
    packet.extend((0..length).map(|_| rand::thread_rng().gen_range(0..16u8)));
    packet.freeze()
}

/// Whether the proxy ends the connection within some seconds
async fn is_sent_away(connection: &Connection) -> bool {
    let gone = async { while connection.recv().await.is_ok() {} };
    timeout(Duration::from_secs(15), gone).await.is_ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn packets_in_the_wrong_phase() -> Result<()> {
    let mut hostile = Hostile::start("phases").await?;
    let other = hostile.join("Alex").await?;
    let lines = hostile.proxy.log_length();
    for phase in 0..5 {
        join_all((0..370u32).step_by(3).map(|id| {
            let hostile = &hostile;
            async move {
                let connection = hostile.connect().await?;
                let name = format!("Wrong{phase}x{id}");
                let reached = until(&connection, &Player::new(&name), phase).await;
                reached.with_context(|| format!("{name} was gone too early: {:?}", connection.disconnect_reason()))?;
                for packet in [id, id + 1, id + 2, 1, 193] {
                    let _ = connection.send_raw(nonsense(packet, 40)).await;
                }
                sleep(Duration::from_millis(500)).await;
                connection.close().await;
                anyhow::Ok(())
            }
        }))
        .await
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    }
    println!("{} lines in the log for 620 clients", hostile.proxy.log_length() - lines);
    hostile.check_and_leave(other).await
}

#[tokio::test(flavor = "multi_thread")]
async fn clients_that_flood() -> Result<()> {
    let mut hostile = Hostile::start("flood").await?;
    let other = hostile.join("Alex").await?;
    let (lines, memory) = (hostile.proxy.log_length(), hostile.proxy.memory().await?);

    // Frames that are none, right at the start
    let connection = hostile.connect().await?;
    connection.enable_compression(0, 1);
    for _ in 0..20_000 {
        if connection.send_raw(nonsense(200, 5)).await.is_err() {
            break;
        }
    }
    ensure!(is_sent_away(&connection).await, "who sends broken frames may stay");

    // Things to do for the proxy and the server, as fast as it goes
    let flooding = hostile.join("Flood").await?;
    let started = Instant::now();
    let mut sent = 0;
    while started.elapsed() < Duration::from_secs(10) && !flooding.has_ended() {
        for _ in 0..500 {
            let swing = AnimatePacket { runtime_entity_id: 1, ..Default::default() };
            if flooding.send(&swing).await.is_err() {
                break;
            }
            sent += 1;
        }
        sleep(Duration::from_millis(5)).await;
    }
    let most = hostile.proxy.memory().await?;
    println!("{sent} packets, {memory:.0} MiB before and {most:.0} MiB then, ended: {:?}", flooding.state().ended);
    flooding.leave().await;
    let logged = hostile.proxy.log_length() - lines;
    ensure!(logged < 100, "{logged} lines in the log");
    ensure!(most < memory + 300.0, "the proxy took {most:.0} MiB");
    hostile.check_and_leave(other).await
}

#[tokio::test(flavor = "multi_thread")]
async fn everybody_can_join_if_the_memory_is_almost_full() -> Result<()> {
    let mut hostile = Hostile::start_with("enough-memory", "4g").await?;
    let other = hostile.join("Alex").await?;
    hostile.check_and_leave(other).await?;
    ensure!(hostile.proxy.log_since(0).iter().any(|line| line.contains("The memory limit is 4096 MiB")));

    // Less than it needs without any player
    let mut full = Hostile::start_with("little-memory", "8m").await?;
    let other = full.join("Alex").await?;
    // Nobody has to leave either
    sleep(Duration::from_secs(12)).await;
    full.check(1, &other).await?;
    full.join("Steve").await?.leave().await;
    full.check_and_leave(other).await?;
    let log = full.proxy.log_since(0).join("\n");
    ensure!(log.matches("What is free is given back").count() == 1, "{log}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn thousands_of_connections() -> Result<()> {
    let mut hostile = Hostile::start("many").await?;
    let other = hostile.join("Alex").await?;
    let mut memory = vec![hostile.proxy.memory().await?];
    for _ in 0..4 {
        let mut open = Vec::new();
        for _ in 0..30 {
            open.extend(join_all((0..100).map(|_| hostile.connect())).await.into_iter().flatten());
        }
        ensure!(open.len() > 2500, "only {} connections", open.len());
        hostile.check(1, &other).await?;
        memory.push(hostile.proxy.memory().await?);
        drop(open);
        sleep(Duration::from_secs(15)).await;
        memory.push(hostile.proxy.memory().await?);
    }
    println!("MiB before, and then with and without them: {memory:.0?}");
    // Without them it depends on when the allocator gives something back. What the first ones left
    // behind is used by the next ones again.
    ensure!(memory[7] < memory[3] * 1.1, "the memory grows: {memory:.0?}");
    hostile.check_and_leave(other).await
}

/// How long players come and go, which `GEYSERITE_HOSTILE_SECONDS` changes
fn duration() -> Duration {
    let seconds = std::env::var("GEYSERITE_HOSTILE_SECONDS").ok().and_then(|seconds| seconds.parse().ok());
    Duration::from_secs(seconds.unwrap_or(60))
}

#[tokio::test(flavor = "multi_thread")]
async fn players_come_and_go() -> Result<()> {
    let mut hostile = Hostile::start("long").await?;
    let other = hostile.join("Alex").await?;
    let end = Instant::now() + duration();
    let play = |index: usize| {
        let hostile = &hostile;
        async move {
            let mut rounds = 0;
            while Instant::now() < end {
                let transport = if index.is_multiple_of(2) { Transport::RakNet } else { Transport::NetherNet };
                let options = Options { transport, ..hostile.options() };
                // Always somebody else, as whoever is kept forever shows then
                let player = Player::new(&format!("Bot{index}x{rounds}"));
                if rounds % 3 == 2 {
                    // Leaves somewhere in the middle of the join, or right after it
                    let patience = Duration::from_millis(rand::thread_rng().gen_range(0..1000));
                    let _ = timeout(patience, Client::join(player, &options)).await;
                } else {
                    let client = Client::join(player, &options).await?;
                    client.walk_to(12.5, 12.5).await?;
                    client.leave().await;
                }
                rounds += 1;
            }
            anyhow::Ok(rounds)
        }
    };
    let watch = async {
        let mut samples = Vec::new();
        while Instant::now() < end {
            samples.push((hostile.proxy.memory().await?, hostile.proxy.open_files()?));
            sleep(duration() / 20).await;
        }
        anyhow::Ok(samples)
    };
    let (rounds, samples) = tokio::join!(join_all((0..10).map(play)), watch);
    let (rounds, samples) = (rounds.into_iter().collect::<Result<Vec<usize>>>()?, samples?);
    println!("{} joins, memory in MiB and open files: {samples:.0?}", rounds.iter().sum::<usize>());
    // What is loaded once is there after the first half
    let (first, last) = samples[samples.len() / 2..].split_at(samples.len() / 4);
    let average = |samples: &[(f64, usize)]| samples.iter().map(|sample| sample.0).sum::<f64>() / samples.len() as f64;
    let (before, now) = (average(first), average(last));
    if now > before * 1.1 {
        bail!("the proxy needs {before:.0} MiB in the middle and {now:.0} MiB at the end");
    }
    hostile.check_and_leave(other).await
}

#[tokio::test(flavor = "multi_thread")]
async fn offers_without_a_connection() -> Result<()> {
    let mut hostile = Hostile::start("offers").await?;
    let other = hostile.join("Alex").await?;
    let mut memory = vec![hostile.proxy.memory().await?];
    let files = hostile.settled_files().await?;
    for _ in 0..3 {
        let answered = join_all((0..8).map(|client| {
            let hostile = &hostile;
            async move {
                let mut answered = 0;
                for index in 0..60 {
                    let player = Player::new(&format!("Offer{client}x{index}"));
                    let claims = player.claims()?;
                    let joining = Connection::connect_nethernet(hostile.proxy.address, &player.key, &claims);
                    // Gone before the path is found, but not before the server answered
                    answered +=
                        usize::from(timeout(Duration::from_millis(100 + index % 5 * 50), joining).await.is_err());
                }
                anyhow::Ok(answered)
            }
        }))
        .await
        .into_iter()
        .sum::<Result<usize>>()?;
        memory.push(hostile.proxy.memory().await?);
        println!("{answered} offers were given up");
        hostile.check(1, &other).await?;
        // The handshake may take 30 seconds
        sleep(Duration::from_secs(35)).await;
        memory.push(hostile.proxy.memory().await?);
    }
    println!("MiB before, and then with and without them: {memory:.0?}");
    ensure!(memory[6] < memory[2] * 1.1, "the memory grows: {memory:.0?}");
    hostile.check_files(files).await?;
    hostile.check_and_leave(other).await
}

#[tokio::test(flavor = "multi_thread")]
async fn connections_without_a_login() -> Result<()> {
    let mut hostile = Hostile::start("silent").await?;
    let other = hostile.join("Alex").await?;
    let nethernet = Options { transport: Transport::NetherNet, ..hostile.options() };
    let another = Client::join(Player::new("Efe"), &nethernet).await?;

    let started = Instant::now();
    let mut silent = Vec::new();
    for index in 0..4 {
        silent.push(hostile.connect().await?);
        let player = Player::new(&format!("Silent{index}"));
        silent.push(Connection::connect_nethernet(hostile.proxy.address, &player.key, &player.claims()?).await?);
    }
    let ended = join_all(silent.iter().map(|connection| async {
        while connection.recv_batch().await.is_ok() {}
        started.elapsed().as_secs()
    }));
    let ended = timeout(Duration::from_secs(60), ended).await?;
    println!("they had to leave after {ended:?} seconds");
    // 30 seconds for the login, and 10 more to read why they have to leave
    ensure!(ended.iter().all(|seconds| (39..45).contains(seconds)), "{ended:?}");
    ensure!(!another.has_ended(), "a player had to leave, too");
    hostile.check(2, &other).await?;
    another.leave().await;
    hostile.check_and_leave(other).await
}

#[tokio::test(flavor = "multi_thread")]
async fn one_player_and_the_health_check() -> Result<()> {
    let mut hostile = Hostile::start("play").await?;
    ensure!(hostile.proxy.is_healthy().await?, "nobody can join");
    let client = hostile.join("Alex").await?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        client.walk_to(12.5, 8.5).await?;
        client.walk_to(8.5, 8.5).await?;
    }
    ensure!(hostile.server.online() == 1 && hostile.proxy.is_healthy().await?);
    client.leave().await;
    sleep(Duration::from_secs(2)).await;
    ensure!(hostile.server.online() == 0, "still {}", hostile.server.online());
    hostile.proxy.only_has(0).await?;
    // Only Linux tells the most
    let most = hostile.proxy.peak_memory().ok();
    println!("{most:.0?} MiB at most, {:.0} MiB at the end", hostile.proxy.memory().await?);
    hostile.proxy.stop().await?;
    ensure!(!hostile.proxy.is_healthy().await?, "healthy without a proxy");
    Ok(())
}
