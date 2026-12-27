//! What is sent for sessions, and what happens without a collector. `geyserite-standalone/tests/telemetry.rs` does the
//! same with the whole program and real clients.

use bedrock_protocol_rs::network::{RakNetStats as Statistics, Traffic};
use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_test_harness::collector::{Collected, Collector, NOTHING};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::exporter::Exporter;
use super::*;
use crate::auth::ClientData;
use crate::config::TelemetryConfig;
use crate::network::DownstreamSession;
use crate::test_allocator::{kept, peak};

fn exporter(endpoint: &str, player_identity: PlayerIdentity) -> Exporter {
    let config = TelemetryConfig { endpoint: endpoint.to_owned(), player_identity, ..Default::default() };
    let variable = |name: &str| (name == "OTEL_EXPORTER_OTLP_TIMEOUT").then(|| "300".to_owned());
    Exporter::new(Settings::read(&config, variable).expect("it is on")).unwrap()
}

fn client_data(game_version: String) -> ClientData {
    ClientData { game_version, ..Default::default() }
}

/// A login that worked
fn login(started_at: u64) -> Login {
    let client = Client { version: "26.40", platform: "Linux", transport: "raknet" };
    let length = Duration::from_secs(1);
    Login { trace: [1; 16], started_at, length, steps: Steps::default(), client, failed: None }
}

fn queue_login(exporter: &Exporter, started_at: u64) {
    exporter.telemetry.queue_login(&mut exporter.telemetry.state.lock(), login(started_at));
}

fn started(collected: &Collected) -> Vec<u64> {
    collected.spans.iter().map(|span| span.time.0).collect()
}

#[tokio::test]
async fn counts_every_byte_of_a_session_once() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::Uuid);
    let session = GeyserSession::shared_for_test().await;
    exporter.telemetry.watch(&session);
    session.set_client_data(client_data("1.26.40".to_owned()));
    session.set_uuid(Uuid::from_u128(5));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (downstream, mut reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
    let (mut server, _) = listener.accept().await.unwrap();
    session.set_downstream(downstream.clone());
    // One byte for the length and one for the id come before the data
    let mut exchange = async |bytes: usize| {
        downstream.send_packet(&RawPacket::new(1, Bytes::from(vec![5; bytes]))).unwrap();
        let mut received = vec![0; bytes + 2];
        server.read_exact(&mut received).await.unwrap();
        server.write_all(&received).await.unwrap();
        server.write_all(&received).await.unwrap();
        for _ in 0..2 {
            assert_eq!(reader.read().await.unwrap().decompressed_size(), bytes);
        }
    };
    let sent = |collected: &Collected, direction| {
        collected.value("geyserite.java.io", &[("network.io.direction", direction)]).unwrap()
    };

    exchange(100).await;
    exporter.export().await;
    assert_eq!(sent(&collector.collected(), "transmit"), 102.0);
    exchange(50).await;
    // Without anything new in between
    exporter.export().await;
    exporter.export().await;
    assert_eq!(sent(&collector.collected(), "transmit"), 154.0);
    exchange(8).await;
    session.telemetry().ends_because(EndReason::KickedByServer);
    session.disconnect("Bye");
    ended(session.clone()).await;
    ended(session).await;
    exporter.export().await;

    let collected = collector.collected();
    assert_eq!((sent(&collected, "transmit"), sent(&collected, "receive")), (164.0, 328.0));
    assert_eq!(collected.value("geyserite.java.packets", &[("network.io.direction", "receive")]), Some(6.0));
    let [end] = &collected.records[..] else { panic!("{:?}", collected.records) };
    assert_eq!(end.attributes["geyserite.java.sent"], 164);
    assert_eq!(end.attributes["geyserite.java.received.uncompressed"], 328);
    assert_eq!(end.attributes["geyserite.disconnect.reason"], "kicked_by_server");
    assert_eq!(end.attributes["geyserite.player.uuid"], Uuid::from_u128(5).to_string());
    assert_eq!(collected.value("geyserite.players.joining", &[]), Some(0.0));
}

/// What a client says about itself can be anything
#[tokio::test]
async fn labels_have_few_values_whatever_clients_claim() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::None);
    for number in 0..60 {
        let session = GeyserSession::shared_for_test().await;
        if number % 2 == 0 {
            session.upstream().write().set_protocol_version(2_000_000 + number);
        }
        exporter.telemetry.watch(&session);
        session.set_client_data(client_data(format!("1.26.claimed-{number}")));
        session.set_username(format!("claimed-{number}"));
        if number % 3 == 0 {
            // They play until the end
            session.telemetry().translated_chunk(&session);
            session.set_upstream_initialized(true);
            session.telemetry().join_if_ready(&session);
        }
        session.disconnect(&format!("claimed-{number}"));
        exporter.telemetry.finish(&session);
    }
    exporter.export().await;

    let collected = collector.collected();
    assert!(!collected.contains("claimed-"));
    assert_eq!((collected.records.len(), collected.points.is_empty()), (60, false));
    let mut series = BTreeMap::<&str, usize>::new();
    for (metric, labels) in collected.points.keys() {
        *series.entry(metric).or_default() += 1;
        let private = ["player", "uuid", "xuid", "session", "address", "server"];
        assert!(!labels.iter().any(|(name, _)| private.iter().any(|it| name.contains(it))), "{metric} has {labels:?}");
    }
    assert!(series.values().all(|count| *count <= LoginStep::ALL.len()), "{series:?}");
    let joins = collected.points.iter().filter(|((name, _), _)| name == "geyserite.joins");
    assert_eq!(joins.map(|(_, point)| point.value).sum::<f64>(), 20.0);
}

#[tokio::test]
async fn only_so_much_waits_for_a_collector_that_is_gone() {
    // Nobody listens there
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let exporter = exporter(&format!("http://{gone}"), PlayerIdentity::None);
    for number in 0..MOST_WAITING as u64 + 88 {
        queue_login(&exporter, number);
    }
    exporter.export().await;
    let state = exporter.telemetry.state.lock();
    assert_eq!((state.logins.len(), state.lost_logins), (MOST_WAITING, 88));
    // The oldest ones are gone
    assert_eq!(state.logins[0].started_at, 88);
    // The metrics were tried, too
    assert_eq!(state.failed_exports, [1, 1, 0]);
    // All of it, also for each player who leaves
    assert!(size_of::<Login>() * MOST_WAITING <= 80 * 1024, "{}", size_of::<Login>());
    assert!(size_of::<End>() * MOST_WAITING <= 200 * 1024, "{}", size_of::<End>());
}

#[tokio::test]
async fn tries_again_only_what_can_work_later() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::None);
    let waiting_and_lost = || {
        let state = exporter.telemetry.state.lock();
        (state.logins.len(), state.lost_logins)
    };
    queue_login(&exporter, 1);
    for status in [503, 429, NOTHING] {
        collector.answer_with(status);
        exporter.export().await;
        assert_eq!(waiting_and_lost(), (1, 0), "{status}");
    }
    collector.answer_with(200);
    queue_login(&exporter, 2);
    exporter.export().await;
    assert_eq!(started(&collector.collected()), [1, 2]);

    // It will never take this one
    collector.answer_with(400);
    queue_login(&exporter, 3);
    exporter.export().await;
    collector.answer_with(200);
    queue_login(&exporter, 4);
    exporter.export().await;
    assert_eq!((started(&collector.collected()), waiting_and_lost()), (vec![1, 2, 4], (0, 1)));
    let lost = collector.collected().value("geyserite.telemetry.lost", &[("signal", "traces")]);
    assert_eq!(lost, Some(1.0));
}

/// Also those who are in the middle of their login, which the list of players doesn't know
#[tokio::test]
async fn who_is_there_at_the_stop_leaves_because_of_it() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::Name);
    let (joining, kicked) = (GeyserSession::shared_for_test().await, GeyserSession::shared_for_test().await);
    for session in [&joining, &kicked] {
        exporter.telemetry.watch(session);
        session.set_client_data(client_data(String::new()));
    }
    kicked.telemetry().ends_because(EndReason::KickedByServer);
    exporter.stop().await;
    let collected = collector.collected();
    let failed = |reason| {
        let labels = [("error.type", reason), ("geyserite.login.step", "bedrock_handshake")];
        collected.value("geyserite.joins.failed", &labels)
    };
    assert_eq!((failed("shutdown"), failed("kicked_by_server"), failed("other")), (Some(1.0), Some(1.0), None));
}

#[tokio::test]
async fn what_a_collector_rejects_is_lost() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::None);
    collector.reject(3);
    // One span each
    (1..=5).for_each(|number| queue_login(&exporter, number));
    exporter.export().await;
    let state = exporter.telemetry.state.lock();
    assert_eq!((state.logins.len(), state.lost_logins, state.failed_exports), (0, 3, [1, 1, 0]));
}

#[tokio::test]
async fn sends_much_in_several_requests() {
    let collector = Collector::start().await.unwrap();
    let exporter = exporter(&collector.endpoint(), PlayerIdentity::None);
    (1..=200).for_each(|number| queue_login(&exporter, number));
    exporter.export().await;
    let collected = collector.collected();
    assert_eq!(started(&collected), (1..=200).collect::<Vec<_>>());
    // Four of them, and the metrics
    assert_eq!((collected.bodies.len(), collector.connections()), (5, 1));
}

#[tokio::test]
async fn a_session_has_nothing_without_telemetry() {
    let session = GeyserSession::shared_for_test().await;
    watch(&session);
    session.telemetry().reached(LoginStep::BedrockHandshake);
    session.telemetry().translated_chunk(&session);
    assert!(session.telemetry().watched().is_none());
    session.disconnect("Bye");
    ended(session).await;
}

/// The numbers in `docs/telemetry.md`
#[tokio::test]
async fn a_player_needs_little() {
    const PLAYERS: usize = 100;
    let mut exporter = None;
    // With the client, which reads the certificates of all authorities
    let once = kept(|| exporter = Some(self::exporter("https://127.0.0.1:9", PlayerIdentity::None)));
    let exporter = exporter.unwrap();
    let mut sessions = Vec::new();
    for _ in 0..PLAYERS {
        sessions.push(GeyserSession::shared_for_test().await);
    }
    // Without the room that the list has left
    exporter.telemetry.state.lock().sessions.reserve_exact(PLAYERS);
    let list = size_of::<Observed>();
    let each = kept(|| sessions.iter().for_each(|session| exporter.telemetry.watch(session))) / PLAYERS + list;
    let mut size = 0;
    let report = peak(|| size = exporter.telemetry.metrics().len());
    let always = 2 * size_of::<Traffic>() + size_of::<Statistics>() + size_of::<SessionTelemetry>();
    println!("{once} bytes, {each} for each player, {always} without telemetry, {report} for a report with {size}");
    assert!(
        each <= 400 && always <= 200 && report <= 128 * 1024 && once <= 1 << 20,
        "{once}, {each}, {always}, {report}"
    );
}
