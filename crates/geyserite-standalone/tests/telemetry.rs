//! What an OpenTelemetry collector hears about players. The numbers are compared with what somebody in between has
//! counted for himself.
#![cfg(unix)]
#![expect(clippy::unwrap_used, reason = "it is a test")]

#[path = "../../geyserite-test-harness/tests/hostile/server.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod server;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, NEWEST};
use geyserite_test_harness::collector::{Collector, NOTHING};
use geyserite_test_harness::Geyserite;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::time::sleep;

use server::Server;

/// Stands between two programs and counts what goes through
#[derive(Default)]
struct Counted {
    to_server: AtomicU64,
    to_proxy: AtomicU64,
    datagrams_to_proxy: AtomicU64,
    datagrams_to_client: AtomicU64,
    /// The server is no longer heard
    is_quiet: AtomicBool,
}

impl Counted {
    fn read(counter: &AtomicU64) -> u64 {
        counter.load(Ordering::Relaxed)
    }
}

async fn pass_on(mut from: OwnedReadHalf, mut to: OwnedWriteHalf, counted: &AtomicU64, is_quiet: &AtomicBool) {
    let mut buffer = vec![0; 64 * 1024];
    while let Ok(size @ 1..) = from.read(&mut buffer).await {
        if !is_quiet.load(Ordering::Relaxed) {
            counted.fetch_add(size as u64, Ordering::Relaxed);
            if to.write_all(&buffer[..size]).await.is_err() {
                return;
            }
        }
    }
}

/// Between Geyserite and the Java server
async fn count_java(server: SocketAddr) -> (SocketAddr, Arc<Counted>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let counted = Arc::new(Counted::default());
    let result = (address, counted.clone());
    tokio::spawn(async move {
        while let Ok((proxy, _)) = listener.accept().await {
            let server = TcpStream::connect(server).await.unwrap();
            let ((from_proxy, to_proxy), (from_server, to_server)) = (proxy.into_split(), server.into_split());
            let counted = counted.clone();
            tokio::spawn(async move {
                let never = AtomicBool::new(false);
                tokio::join!(
                    pass_on(from_proxy, to_server, &counted.to_server, &never),
                    pass_on(from_server, to_proxy, &counted.to_proxy, &counted.is_quiet)
                )
            });
        }
    });
    result
}

/// Between a single client and Geyserite. Counts the datagrams of the connection, which are not the ones before it.
async fn count_bedrock(proxy: SocketAddr) -> (SocketAddr, Arc<Counted>) {
    const VALID: u8 = 0x80;
    let to_client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let to_proxy = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let address = to_client.local_addr().unwrap();
    let counted = Arc::new(Counted::default());
    let result = (address, counted.clone());
    tokio::spawn(async move {
        let (mut client, mut from_client, mut from_proxy) = (None, [0; 2048], [0; 2048]);
        loop {
            let (received, datagrams, bytes) = tokio::select! {
                Ok((size, sender)) = to_client.recv_from(&mut from_client) => {
                    client = Some(sender);
                    to_proxy.send_to(&from_client[..size], proxy).await.unwrap();
                    (&from_client[..size], &counted.datagrams_to_proxy, &counted.to_proxy)
                }
                Ok((size, _)) = to_proxy.recv_from(&mut from_proxy) => {
                    to_client.send_to(&from_proxy[..size], client.unwrap()).await.unwrap();
                    (&from_proxy[..size], &counted.datagrams_to_client, &counted.to_server)
                }
            };
            if received[0] & VALID != 0 {
                datagrams.fetch_add(1, Ordering::Relaxed);
                bytes.fetch_add(received.len() as u64, Ordering::Relaxed);
            }
        }
    });
    result
}

/// Without the pings for the server list, which are connections to the Java server too
async fn start(folder: &Path, java: SocketAddr, telemetry: &str, variables: &[(&str, &str)]) -> Geyserite {
    let config = format!(
        "remote: {{ address: localhost, port: {}, auth-type: offline }}
advanced: {{ bedrock: {{ validate-bedrock-login: false }} }}
motd: {{ passthrough-motd: false, passthrough-player-counts: false }}
telemetry: {{ {telemetry} }}
",
        java.port()
    );
    let mut variables = variables.to_vec();
    variables.push(("OTEL_METRIC_EXPORT_INTERVAL", "1000"));
    let binary = Path::new(env!("CARGO_BIN_EXE_geyserite"));
    Geyserite::start_with_config(binary, folder, &config, &variables).await.unwrap()
}

fn options(server: SocketAddr, transport: Transport) -> Options {
    Options {
        server,
        transport,
        version: NEWEST,
        keeps: Keeps::Nothing,
        keeps_blocks: false,
        is_original: false,
        answers_at_once: false,
        downloads_packs: false,
    }
}

/// Everything that the program said
fn log(geyserite: &Geyserite) -> String {
    geyserite.log_since(0).join("\n")
}

/// Waits for a line of the log.
async fn until_logged(geyserite: &Geyserite, text: &str) {
    let started = Instant::now();
    while !log(geyserite).contains(text) {
        assert!(started.elapsed() < Duration::from_secs(20), "{text} isn't in the log:\n{}", log(geyserite));
        sleep(Duration::from_millis(20)).await;
    }
}

const RAKNET: (&str, &str) = ("geyserite.client.transport", "raknet");
const RECEIVE: [(&str, &str); 1] = [("network.io.direction", "receive")];
const TRANSMIT: [(&str, &str); 1] = [("network.io.direction", "transmit")];

#[tokio::test(flavor = "multi_thread")]
async fn a_collector_hears_what_a_player_used() {
    let server = Server::start().await.unwrap();
    let (java, java_counted) = count_java(server.address).await;
    let collector = Collector::start().await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    let variables = [
        ("OTEL_EXPORTER_OTLP_ENDPOINT", &*collector.endpoint()),
        ("OTEL_EXPORTER_OTLP_HEADERS", "authorization=Bearer%20secret-of-the-collector"),
        ("OTEL_EXPORTER_OTLP_COMPRESSION", "gzip"),
        ("OTEL_SERVICE_NAME", "lobby"),
    ];
    // The variables come before the config
    let mut geyserite = start(folder.path(), java, "endpoint: 'http://127.0.0.1:9'", &variables).await;
    let (bedrock, bedrock_counted) = count_bedrock(geyserite.address).await;

    let player = Player::new("Steve");
    let xuid = player.xuid.clone();
    let client = Client::join(player, &options(bedrock, Transport::RakNet)).await.unwrap();
    let labels = [("geyserite.client.version", NEWEST.name), ("geyserite.client.platform", "Android"), RAKNET];
    collector
        .until("the player", |it| {
            assert!(it.value("geyserite.joins", &labels).is_none_or(|joins| joins == 1.0));
            (it.value("geyserite.players", &[])? == 1.0 && it.value("geyserite.clients", &labels)? == 1.0).then_some(())
        })
        .await
        .unwrap();
    client.walk_to(12.5, 8.5).await.unwrap();

    // Then everything has been read that was counted
    java_counted.is_quiet.store(true, Ordering::Relaxed);
    sleep(Duration::from_millis(500)).await;
    client.leave().await;
    let end = collector.until("the end of the session", |it| it.records.first().cloned()).await.unwrap();
    assert_eq!(end.name, "geyserite.session.end");
    let number = |name: &str| end.attributes[name].as_u64().unwrap_or_else(|| panic!("{name} is no number"));
    assert_eq!(number("geyserite.java.sent"), Counted::read(&java_counted.to_server));
    assert_eq!(number("geyserite.java.received"), Counted::read(&java_counted.to_proxy));
    // Nothing here is large enough to be compressed, and then a packet has one more byte that says so
    let more = number("geyserite.java.received") - number("geyserite.java.received.uncompressed");
    let packets = number("geyserite.java.received.packets");
    assert!((packets - 2..=packets).contains(&more), "{more} more bytes for {packets} packets");

    // Some datagrams can still be on their way when the session ends
    let is_close = |name: &str, counted: &AtomicU64, late: u64| {
        let (number, counted) = (number(name), Counted::read(counted));
        assert!(number <= counted && counted - number <= late, "{name} is {number} instead of {counted}");
    };
    is_close("geyserite.bedrock.network.received.datagrams", &bedrock_counted.datagrams_to_proxy, 5);
    is_close("geyserite.bedrock.network.sent.datagrams", &bedrock_counted.datagrams_to_client, 5);
    is_close("geyserite.bedrock.network.received", &bedrock_counted.to_proxy, 1000);
    is_close("geyserite.bedrock.network.sent", &bedrock_counted.to_server, 1000);
    assert!(number("geyserite.bedrock.network.sent") > number("geyserite.bedrock.sent"));
    assert!(number("geyserite.bedrock.sent.uncompressed") > number("geyserite.bedrock.sent"));
    assert!(number("geyserite.bedrock.sent.packets") > 100);
    assert_eq!(number("geyserite.chunks.translated"), 81);
    assert_eq!(number("geyserite.server.switches"), 0);
    let text = |name: &str| end.attributes[name].as_str().unwrap().to_owned();
    assert_eq!(
        (text("geyserite.disconnect.reason"), text("server.address")),
        ("client_left".into(), "localhost".into())
    );
    assert_eq!((number("server.port"), text("geyserite.client.version")), (java.port().into(), NEWEST.name.into()));
    assert_eq!(end.attributes["geyserite.session.joined"], true);

    // The sums of all sessions are the same, as nobody else was here
    let reason = [("geyserite.disconnect.reason", "client_left")];
    collector.until("the sums", |it| (it.value("geyserite.disconnects", &reason)? == 1.0).then_some(())).await.unwrap();
    {
        let collected = collector.collected();
        let sum = |name: &str, labels: &[(&str, &str)]| collected.value(name, labels).unwrap() as u64;
        for (metric, attribute) in
            [("java.io", "java"), ("bedrock.io", "bedrock"), ("bedrock.network.io", "bedrock.network")]
        {
            let metric = format!("geyserite.{metric}");
            assert_eq!(sum(&metric, &RECEIVE), number(&format!("geyserite.{attribute}.received")), "{metric}");
            assert_eq!(sum(&metric, &TRANSMIT), number(&format!("geyserite.{attribute}.sent")), "{metric}");
        }
        assert_eq!((sum("geyserite.chunks.translated", &[]), sum("geyserite.players", &[])), (81, 0));
        assert_eq!(sum("geyserite.clients", &labels), 0);
        for measured in ["tick", "translation", "session"] {
            let name = format!("geyserite.{measured}.duration");
            assert!(collected.point(&name, &[]).unwrap().count.unwrap() > 0, "{name}");
        }
        assert!(sum("process.memory.usage", &[]) > 1 << 20 && sum("geyserite.memory.peak", &[]) > 1 << 20);
        assert_eq!(collected.resource["service.name"], "lobby");

        // The login has its steps, one after the other
        let (login, steps) = collected.spans.split_first().unwrap();
        assert_eq!((&*login.name, login.failed, login.trace == end.trace), ("login", false, true));
        let names: Vec<_> = steps.iter().map(|step| &*step.name).collect();
        assert_eq!(
            names,
            [
                "bedrock_handshake",
                "resource_packs",
                "authentication",
                "java_connect",
                "java_login",
                "configuration",
                "first_chunk",
                "client_ready"
            ]
        );
        assert!(steps.iter().all(|step| step.trace == login.trace && step.parent == login.id && !step.failed));
        assert_eq!((steps[0].time.0, steps[7].time.1 <= login.time.1), (login.time.0, true));
        assert!(steps.windows(2).all(|two| two[0].time.1 == two[1].time.0));

        // Nobody can tell from it who it was
        for private in ["Steve", &xuid, "127.0.0.1", "secret-of-the-collector"] {
            assert!(!collected.contains(private), "{private} was sent");
        }
        assert!(collected.heads.iter().all(|head| head.contains("Bearer secret-of-the-collector")));
    }

    let line = |text: &str| log(&geyserite).lines().find(|line| line.contains(text)).map(str::to_owned);
    let line = line("Bedrock: ").expect("the log says what they used");
    assert!(line.contains(" sent, ") && line.contains("Java: ") && line.contains("(after 0:00:"), "{line}");
    geyserite.stop().await.unwrap();
    assert!(!log(&geyserite).contains("secret-of-the-collector"));
}

#[tokio::test(flavor = "multi_thread")]
async fn who_is_there_at_the_end_and_who_never_got_in_count_too() {
    let server = Server::start().await.unwrap();
    let collector = Collector::start().await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    // Without gzip, or the names could not be found
    let telemetry = format!("endpoint: '{}', player-identity: name", collector.endpoint());
    let mut geyserite = start(folder.path(), server.address, &telemetry, &[]).await;

    let kicked = Client::join(Player::new("KickLogin"), &options(geyserite.address, Transport::RakNet)).await;
    assert!(kicked.is_err());
    let failed = [("error.type", "kicked_by_server"), ("geyserite.login.step", "java_login")];
    collector
        .until("who failed", |it| (it.value("geyserite.joins.failed", &failed)? == 1.0).then_some(()))
        .await
        .unwrap();
    let login = collector.collected().spans.first().cloned().unwrap();
    assert!(login.failed && login.attributes["error.type"] == "kicked_by_server", "{login:?}");

    let client = Client::join(Player::new("Alex"), &options(geyserite.address, Transport::NetherNet)).await.unwrap();
    collector.until("the player", |it| (it.value("geyserite.players", &[])? == 1.0).then_some(())).await.unwrap();
    geyserite.stop().await.unwrap();
    let end = collector.until("the end of the session", |it| it.records.get(1).cloned()).await.unwrap();
    assert_eq!(end.attributes["geyserite.disconnect.reason"], "shutdown");
    assert_eq!(end.attributes["geyserite.client.transport"], "nethernet");
    assert_eq!(end.attributes["geyserite.player.name"], "Alex");
    let number = |name: &str| end.attributes[&format!("geyserite.bedrock.{name}")].as_u64().unwrap();
    assert!(number("network.sent") > number("sent") && number("network.received") > number("received"));
    assert!(number("network.sent.datagrams") > 20 && number("network.received.datagrams") > 20);
    drop(client);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collector_that_never_answers_holds_nobody_up() {
    let server = Server::start().await.unwrap();
    let collector = Collector::start().await.unwrap();
    collector.answer_with(NOTHING);
    let folder = tempfile::tempdir().unwrap();
    let telemetry = format!("endpoint: '{}'", collector.endpoint());
    let variables = [("OTEL_EXPORTER_OTLP_TIMEOUT", "500")];
    let mut geyserite = start(folder.path(), server.address, &telemetry, &variables).await;

    let client = Client::join(Player::new("Steve"), &options(geyserite.address, Transport::RakNet)).await.unwrap();
    until_logged(&geyserite, "The telemetry collector doesn't get the traces, it takes too long").await;
    let started = Instant::now();
    client.walk_to(12.5, 8.5).await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());

    // It gets everything once it answers
    collector.answer_with(200);
    until_logged(&geyserite, "The telemetry collector gets the traces again").await;
    let failed = [("signal", "traces")];
    collector
        .until("what failed", |it| (it.value("geyserite.telemetry.failed", &failed)? >= 1.0).then_some(()))
        .await
        .unwrap();
    assert_eq!(collector.collected().spans.first().unwrap().name, "login");

    // It doesn't hold up the end either
    collector.answer_with(NOTHING);
    let started = Instant::now();
    geyserite.stop().await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_asked_if_it_is_off() {
    let server = Server::start().await.unwrap();
    let collector = Collector::start().await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    let telemetry = format!("endpoint: '{}'", collector.endpoint());
    let mut geyserite = start(folder.path(), server.address, &telemetry, &[("OTEL_SDK_DISABLED", "true")]).await;
    let client = Client::join(Player::new("Steve"), &options(geyserite.address, Transport::RakNet)).await.unwrap();
    // More than a report would need
    sleep(Duration::from_secs(2)).await;
    client.leave().await;
    until_logged(&geyserite, "Bedrock: ").await;
    geyserite.stop().await.unwrap();
    assert_eq!(collector.connections(), 0);
    assert!(!log(&geyserite).contains("elemetry"));
}
