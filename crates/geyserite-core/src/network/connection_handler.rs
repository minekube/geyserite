//! Starts a session for every client that connects, and hands it the packets of the client
//!
//! Ported from: org/geysermc/geyser/network/GeyserServerInitializer.java
//! Ported from: org/geysermc/geyser/network/bedrock/InvalidPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserServerInitializer.java

use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::{Connection, ConnectionError, DisconnectReason};
use bytes::Bytes;
use futures::FutureExt;
use geyserite_api::DefineNetworkChannelsState;
use tokio::sync::Semaphore;
use tokio::time::{sleep_until, timeout, Instant};

use super::api::define_network_channels;
use super::DownstreamSession;
use super::game_outcome_reporter::GameOutcomeReporter;
use super::handler::{PacketHandler, PacketResult};
use super::login_packet_handler::LoginPacketHandler;
use super::place::in_place;
use super::protocol::DEFAULT_BEDROCK_PROTOCOL;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;
use crate::session::cache::WaypointCache;
use crate::session::event_loop::{panic_message, WaitingBytes};
use crate::session::GeyserSession;
use crate::telemetry::{self, EndReason};
use crate::text::GeyserLocale;

/// How often to look whether a client that says nothing is still there
const CLOSED_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// How long a client has to log in. Java waits forever, and anybody could fill the memory with such connections.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);

/// It may take so many times as long if we are the ones who are slow, but not forever: a client could keep us busy
const LONGEST_LOGIN: u32 = 2;

/// Who handles the packets of a client
enum Handler {
    Login(LoginPacketHandler),
    Upstream(Box<PacketHandler>),
}

impl Handler {
    async fn handle(&mut self, session: &GeyserSession, id: u32, data: bytes::Bytes) -> PacketResult {
        match self {
            // In a box, or the task would have room for the login during the whole game
            Self::Login(login) => match Box::pin(login.handle_packet(id, data)).await {
                Ok(Some(upstream)) => *self = Self::Upstream(Box::new(upstream)),
                Ok(None) => {}
                Err(failed) => return failed,
            },
            Self::Upstream(upstream) => {
                if let Some((id, data)) = session.bedrock_packet_received(id, data) {
                    return upstream.handle_packet_raw(id, data).await;
                }
            }
        }
        PacketResult::Handled
    }

    /// Waits until the client should get the next part of a resource pack it asked for
    async fn next_chunk_is_due(&self) {
        match self {
            Self::Login(_) => std::future::pending().await,
            Self::Upstream(upstream) => upstream.packs.next_chunk_is_due().await,
        }
    }

    async fn send_next_chunk(&mut self) -> PacketResult {
        if let Self::Upstream(upstream) = self {
            upstream.packs.send_next_chunk();
        }
        PacketResult::Handled
    }
}

/// Creates the session of a new connection and starts to read its packets
///
/// Ported from: `GeyserServerInitializer.initSession`
pub(super) fn init_session(geyser: &Geyser, connection: Connection, outcomes: &Arc<GameOutcomeReporter>) {
    let ticket = connection.nethernet_ticket().cloned();
    let inventory_translators = geyser.inventory_translator_registry().clone();
    // The version of the client is only known after its first packet
    let session = Arc::new(GeyserSession::new(connection, DEFAULT_BEDROCK_PROTOCOL, inventory_translators));
    session.set_self_ref(&session);
    telemetry::watch(&session);
    if let Some(ticket) = ticket {
        session.upstream().write().set_outcome(outcomes.player(ticket));
    }
    session.start_event_loop();
    WaypointCache::define_styles(&session, geyser.event_bus());
    define_network_channels(&session, DefineNetworkChannelsState::Created);
    #[cfg(feature = "packet-capture")]
    session.init_packet_capture(&geyser.config().advanced.packet_capture);

    let privacy_policy = geyser.privacy_policy().clone();
    tokio::spawn(async move {
        handle_client(&session, &privacy_policy, LOGIN_TIMEOUT).await;
        telemetry::ended(session).await;
    });
}

/// What the next packets are read from
enum Received {
    Batch(Bytes),
    /// From an extension
    Packet((u32, Bytes)),
}

/// A batch with more bytes needs a place in [`LARGE_IN_WORK`]
const LARGE_BATCH: usize = 4 * 1024;

/// How many large batches of clients, which are logins nearly always, are read at the same time. A login has a
/// skin in it, and needs several times as much as it had on its way. Whoever waits for the keys of Mojang
/// doesn't keep it.
static LARGE_IN_WORK: Semaphore = Semaphore::const_new(PLACES);
const PLACES: usize = 4;

/// Whoever waited for so long goes on without a place
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Handles the packets of a client until its connection is closed. That ends the session, too.
async fn handle_client(session: &Arc<GeyserSession>, privacy_policy: &Arc<PrivacyPolicy>, login_timeout: Duration) {
    let connection = session.upstream().read().connection();
    let mut handler = Handler::Login(LoginPacketHandler::new(session.clone()));
    // Packets could get lost if this stopped to receive because an extension has one
    let mut receiving = pin!(connection.recv_batch());
    let latest = Instant::now() + login_timeout * LONGEST_LOGIN;
    let mut login_over = Instant::now() + login_timeout;
    loop {
        let logs_in = matches!(handler, Handler::Login(_)) && !session.is_closed();
        if logs_in && Instant::now() >= login_over {
            tracing::debug!("Disconnecting a client that didn't log in");
            session.telemetry().ends_because(EndReason::LoginTimedOut);
            session.disconnect(&end_message(Some(DisconnectReason::TimedOut)));
            continue;
        }
        let received = tokio::select! {
            received = receiving.as_mut() => {
                receiving.set(connection.recv_batch());
                if session.is_closed() {
                    // The client has to leave, but may still send something until it does
                    while_counting(session, connection.discard()).await;
                    break;
                }
                received.map(Received::Batch)
            }
            packet = session.network().next_from_client() => Ok(Received::Packet(packet)),
            () = handler.next_chunk_is_due() => {
                handle(session, handler.send_next_chunk(), privacy_policy).await;
                continue;
            }
            () = sleep_until(login_over), if logs_in => continue,
            () = closed(session, &connection) => break,
        };
        // Until its packets are handled, which need at least as much
        let _counted = match &received {
            Ok(Received::Batch(batch)) => Some(WaitingBytes::new(session.event_loop(), batch.len())),
            _ => None,
        };
        let started = Instant::now();
        let place = match &received {
            Ok(Received::Batch(batch)) if batch.len() > LARGE_BATCH => {
                let place = while_counting(session, timeout(LONGEST_WAIT, LARGE_IN_WORK.acquire())).await;
                place.ok().and_then(Result::ok)
            }
            _ => None,
        };
        let handled = in_place(place, async {
            let packets = match received? {
                Received::Batch(batch) => connection.decode(batch)?,
                Received::Packet(packet) => vec![packet],
            };
            for (id, data) in packets {
                if !session.is_closed() {
                    handle_packet(session, &mut handler, id, data, privacy_policy).await;
                    wait_for_server(session, &connection).await;
                }
            }
            Ok::<_, ConnectionError>(())
        });
        let handled = while_counting(session, handled).await;
        // The client can't help it if this took long
        login_over = latest.min(login_over + started.elapsed());
        match handled {
            Ok(()) => {}
            Err(_) if connection.is_closed_async().await => break,
            // One report per connection is enough
            Err(_) if session.is_closed() => {}
            Err(error) => {
                report_exception(session, &error, privacy_policy);
                session.telemetry().ends_because(EndReason::ClientError);
                session.disconnect("An internal error occurred!");
            }
        }
    }
    // Not in one line, as the connection would stay locked until the session has ended. That reads it again, and waits
    // for ever if somebody wants to write to it in between.
    let reason = session.upstream().read().disconnect_reason();
    session.telemetry().ends_because(EndReason::of_connection(reason));
    session.disconnect(&end_message(reason));
}

/// Waits until the connection is closed, which a client that is gone doesn't tell
async fn closed(session: &GeyserSession, connection: &Connection) {
    while !connection.is_closed_async().await {
        tokio::time::sleep(CLOSED_CHECK_INTERVAL).await;
        // It doesn't tick before the login and after its end, but what waits changes
        session.count_what_waits();
    }
}

/// Does something that can take longer. Without the ticks nobody else would tell the budget what waits meanwhile.
async fn while_counting<T>(session: &GeyserSession, future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    loop {
        if let Ok(done) = timeout(CLOSED_CHECK_INTERVAL, future.as_mut()).await {
            return done;
        }
        session.count_what_waits();
    }
}

fn report_exception(session: &GeyserSession, error: &dyn std::fmt::Display, privacy_policy: &Arc<PrivacyPolicy>) {
    tracing::error!(
        "Exception caught in session of {}: {}",
        privacy_policy.detail(&session.bedrock_username()),
        privacy_policy.detail(error)
    );
}

/// Makes the client wait while the Java server reads slower than the client sends. If that takes too
/// long, the queue of its transport is full and it has to leave.
async fn wait_for_server(session: &GeyserSession, connection: &Connection) {
    let behind = || {
        let downstream = session.downstream().read();
        downstream.as_ref().is_some_and(DownstreamSession::is_behind)
    };
    while behind() && !connection.is_closed() && connection.disconnect_reason().is_none() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn handle_packet(
    session: &GeyserSession,
    handler: &mut Handler,
    id: u32,
    data: bytes::Bytes,
    privacy_policy: &Arc<PrivacyPolicy>,
) {
    handle(session, handler.handle(session, id, data), privacy_policy).await;
}

/// Ends the session if that fails
async fn handle(
    session: &GeyserSession,
    handling: impl Future<Output = PacketResult>,
    privacy_policy: &Arc<PrivacyPolicy>,
) {
    let (cause, reason) = match AssertUnwindSafe(handling).catch_unwind().await {
        Ok(PacketResult::Handled) => return session.wait_for_room().await,
        Ok(PacketResult::Illegal) => {
            tracing::error!("Illegal packet from {}", privacy_policy.detail(&session.bedrock_username()));
            (EndReason::ClientError, "Invalid packet received!")
        }
        Ok(PacketResult::Failed) => {
            tracing::error!("Exception caught in session of {}", privacy_policy.detail(&session.bedrock_username()));
            (EndReason::InternalError, "An internal error occurred!")
        }
        Err(panic) => {
            report_exception(session, &panic_message(&*panic), privacy_policy);
            (EndReason::InternalError, "An internal error occurred!")
        }
    };
    session.telemetry().ends_because(cause);
    session.disconnect(reason);
}

/// Why the client is gone
///
/// Ported from: `UpstreamPacketHandler.onDisconnect`
fn end_message(reason: Option<DisconnectReason>) -> String {
    let key = match reason {
        None | Some(DisconnectReason::ClosedByRemotePeer) => "geyser.network.disconnect.closed_by_remote_peer",
        Some(DisconnectReason::ConnectionLost | DisconnectReason::TimedOut) => "geyser.network.disconnect.timed_out",
        Some(reason) => return format!("{reason:?}"),
    };
    GeyserLocale::get_locale_string_log(key)
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{DisconnectPacket, RequestNetworkSettingsPacket, SetTimePacket};
    use geyserite_api::network::message::HandlerState;
    use geyserite_api::MessageDirection;

    use std::sync::atomic::{AtomicBool, Ordering};

    use super::super::handler::packet_ids;
    use super::*;
    use crate::network::api::{bedrock_channel, define_event};
    use crate::session::waiting_budget::Place;

    #[tokio::test]
    async fn a_client_that_is_gone_leaves_the_java_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_logged_in(true);
        session.set_downstream(downstream.clone());

        let connection = session.upstream().read().connection();
        let handling = tokio::spawn({
            let session = session.clone();
            async move { handle_client(&session, &Arc::new(PrivacyPolicy::new(false)), LOGIN_TIMEOUT).await }
        });
        assert!(!downstream.is_closed());
        connection.close().await;
        handling.await.unwrap();
        assert!(session.is_closed());
        assert!(downstream.is_closed());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn the_upstream_is_not_locked_while_the_session_ends() {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let connection = session.upstream().read().connection();
        connection.close().await;
        // The end of the session waits for this
        let downstream = session.downstream().write();
        let handling = tokio::spawn({
            let session = session.clone();
            async move { handle_client(&session, &Arc::new(PrivacyPolicy::new(false)), LOGIN_TIMEOUT).await }
        });
        while !session.is_disconnecting() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let is_free = session.upstream().try_write_for(Duration::from_secs(5)).is_some();
        drop(downstream);
        handling.await.unwrap();
        assert!(is_free && session.is_closed());
    }

    #[tokio::test]
    async fn who_never_logs_in_has_to_leave() {
        const PATIENCE: Duration = Duration::from_millis(500);
        let mut listener = crate::session::listener_for_test().await;
        let address = listener.address();
        // One says nothing, the other one starts to log in and then says nothing
        for starts in [false, true] {
            let (client, accepted) = tokio::join!(Connection::connect_raknet(address), listener.accept());
            let (client, session) = (client.unwrap(), GeyserSession::shared_for_test_on(accepted.unwrap()));
            session.start_event_loop();
            let handling = tokio::spawn({
                let session = session.clone();
                async move { handle_client(&session, &Arc::new(PrivacyPolicy::new(false)), PATIENCE).await }
            });
            let started = Instant::now();
            if starts {
                let request = RequestNetworkSettingsPacket { protocol_version: DEFAULT_BEDROCK_PROTOCOL };
                client.send(&request).await.unwrap();
            }
            // The settings and why it has to leave. It would be thrown out if it stayed after that
            for _ in 0..1 + usize::from(starts) {
                timeout(Duration::from_secs(10), client.recv_batch()).await.expect("nothing is sent").unwrap();
            }
            assert!(started.elapsed() >= PATIENCE, "{:?}", started.elapsed());
            client.close().await;
            timeout(Duration::from_secs(10), handling).await.expect("the client is gone").unwrap();
            assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);
        }
    }

    #[tokio::test]
    async fn who_keeps_us_busy_has_to_leave_too() {
        // So that every large batch has to wait for a place
        let _taken = LARGE_IN_WORK.acquire_many(PLACES as u32).await.unwrap();
        let mut listener = crate::session::listener_for_test().await;
        let (client, accepted) = tokio::join!(Connection::connect_raknet(listener.address()), listener.accept());
        let (client, session) = (client.unwrap(), GeyserSession::shared_for_test_on(accepted.unwrap()));
        session.start_event_loop();
        // A packet for another player of a split screen, which is ignored
        let mut ignored = vec![0; LARGE_BATCH * 2];
        ignored[..2].copy_from_slice(&[0x81, 0x20]);
        for _ in 0..4 {
            client.send_raw(ignored.clone().into()).await.unwrap();
        }
        let started = Instant::now();
        let policy = Arc::new(PrivacyPolicy::new(false));
        let handling = tokio::spawn({
            let session = session.clone();
            async move { handle_client(&session, &policy, Duration::from_millis(500)).await }
        });
        while !session.is_closed() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let stayed = started.elapsed();
        assert!((LONGEST_WAIT..LONGEST_WAIT * 3).contains(&stayed), "{stayed:?}");
        client.close().await;
        handling.await.unwrap();
    }

    #[tokio::test]
    async fn what_waits_still_counts_right_while_a_client_leaves() {
        // Nobody answers this connection, so it takes a while
        let session = GeyserSession::shared_for_test().await;
        assert!(session.upstream().read().send(vec![7; 200_000].into()));
        session.disconnect("Bye");
        let share = session.event_loop().share().clone();
        // The last tick was before the queues got empty
        share.set(Place::ToServer, 1_000_000);
        let connection = session.upstream().read().connection();
        let _ = tokio::time::timeout(CLOSED_CHECK_INTERVAL * 3 / 2, closed(&session, &connection)).await;
        assert_eq!(share.bytes(Place::ToServer), 0);
    }

    #[tokio::test]
    async fn what_waits_counts_before_the_login() {
        const BATCH: usize = 50_000;
        let mut listener = crate::session::listener_for_test().await;
        let client = rak_rs::Client::default();
        let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
        let client = client.unwrap();
        let session = Arc::new(GeyserSession::on_connection_for_test(connection.unwrap()));
        session.set_self_ref(&session);
        let share = session.event_loop().share().clone();
        // The first one waits for a place, and nobody reads the second one meanwhile
        let places = LARGE_IN_WORK.acquire_many(PLACES as u32).await.unwrap();
        let handling = tokio::spawn({
            let session = session.clone();
            async move { handle_client(&session, &Arc::new(PrivacyPolicy::new(false)), LOGIN_TIMEOUT).await }
        });
        for _ in 0..2 {
            client.send([vec![0xfe], vec![7; BATCH]].concat().into(), rak_rs::Reliability::ReliableOrdered).unwrap();
        }
        let start = std::time::Instant::now();
        while share.bytes(Place::Reading) < BATCH || share.bytes(Place::ToServer) < BATCH {
            assert!(start.elapsed() < LONGEST_WAIT - Duration::from_secs(1), "it does not count");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        drop(places);
        client.close().await;
        handling.await.unwrap();
        assert!(session.is_closed());
        assert_eq!(share.bytes(Place::Reading), 0);
    }

    /// The handler of a client that logged in
    fn upstream(session: &Arc<GeyserSession>) -> Handler {
        Handler::Upstream(Box::new(PacketHandler::new(session.clone())))
    }

    /// A player, a packet that an extension sends in their place, and whether the extension also got it
    async fn with_packet_of_extension() -> (Arc<GeyserSession>, (u32, bytes::Bytes), Arc<AtomicBool>) {
        let session = GeyserSession::shared_for_test().await;
        let handled = Arc::new(AtomicBool::new(false));
        let event = define_event(&session, DefineNetworkChannelsState::Created);
        let channel = bedrock_channel::<SetTimePacket>("test");
        let builder = event.define_packet(&channel).serverbound({
            let handled = handled.clone();
            move |_| {
                handled.store(true, Ordering::Release);
                Ok(HandlerState::Handled)
            }
        });
        builder.register().unwrap();
        let network = event.connection().network();
        network.send_packet(&channel, &SetTimePacket { time: 1 }, MessageDirection::Serverbound, &[]).unwrap();

        let packet = session.network().next_from_client().await;
        (session, packet, handled)
    }

    #[tokio::test]
    async fn an_extension_cannot_speak_for_a_client_before_its_login() {
        let policy = Arc::new(PrivacyPolicy::new(false));
        let (session, (id, data), handled) = with_packet_of_extension().await;
        let mut login = Handler::Login(LoginPacketHandler::new(session.clone()));
        handle_packet(&session, &mut login, id, data, &policy).await;
        assert!(session.is_closed());
        assert!(!handled.load(Ordering::Acquire));

        let (session, (id, data), handled) = with_packet_of_extension().await;
        handle_packet(&session, &mut upstream(&session), id, data, &policy).await;
        assert!(!session.is_closed());
        assert!(handled.load(Ordering::Acquire));
    }

    #[tokio::test]
    async fn a_client_waits_for_a_slow_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
        let session = GeyserSession::shared_for_test().await;
        session.set_downstream(downstream.clone());
        let connection = session.upstream().read().connection();
        // More than the system takes, although these are only a few packets
        for _ in 0..32 {
            let packet = geyserite_protocol_java::packet::RawPacket::new(1, vec![0; 1024 * 1024].into());
            downstream.send_packet(&packet).unwrap();
        }
        let wait = || tokio::time::timeout(Duration::from_millis(200), wait_for_server(&session, &connection));
        assert!(wait().await.is_err());
        // Not if one of them is gone
        downstream.close();
        assert!(wait().await.is_ok());
    }

    #[tokio::test]
    async fn illegal_and_broken_packets_leave_the_java_server() {
        let packets = [
            // Only a server starts the game
            (11, "An internal error occurred!"),
            // Clients move with their input instead of this packet
            (19, "Invalid packet received!"),
        ];
        for (id, message) in packets {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let (downstream, _reader) =
                DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
            let session = GeyserSession::shared_for_test().await;
            session.set_downstream(downstream.clone());

            let mut handler = upstream(&session);
            let policy = Arc::new(PrivacyPolicy::new(false));
            handle_packet(&session, &mut handler, id, bytes::Bytes::from_static(&[0]), &policy).await;
            assert!(session.is_closed(), "{id}");
            assert!(downstream.is_closed(), "{id}");
            let kick = session.take_sent::<DisconnectPacket>();
            assert!(format!("{kick:?}").contains(message), "{id}: {kick:?}");
        }
    }

    #[tokio::test]
    async fn packets_that_nobody_needs_are_ignored() {
        let session = GeyserSession::shared_for_test().await;
        let mut handler = upstream(&session);
        let policy = Arc::new(PrivacyPolicy::new(false));
        // The skin of a player, one that belongs to the login, and one that doesn't exist
        for id in [93, packet_ids::LOGIN, 9999] {
            handle_packet(&session, &mut handler, id, bytes::Bytes::from_static(&[0]), &policy).await;
        }
        assert!(!session.is_closed());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_ping_is_answered_while_the_others_wait() {
        use bedrock_protocol_rs::packet::{NetworkStackLatencyPacket, SetPlayerGameTypePacket, VersionedPacket};

        let session = GeyserSession::shared_for_test().await;
        session.start_event_loop();
        let mut handler = upstream(&session);
        let policy = Arc::new(PrivacyPolicy::new(false));
        let (go_on, blocked) = std::sync::mpsc::channel::<()>();
        session.execute_in_event_loop(move |_| _ = blocked.recv());
        session.send_network_latency_stack_packet(5, false, |session| session.set_world_name("pong".into()));

        let version = session.protocol_version();
        let mut game_type = bytes::BytesMut::new();
        SetPlayerGameTypePacket::new(1).serialize(&mut game_type, version).unwrap();
        handle_packet(&session, &mut handler, SetPlayerGameTypePacket::packet_id(), game_type.freeze(), &policy).await;
        let mut ping = bytes::BytesMut::new();
        NetworkStackLatencyPacket { timestamp: 5, needs_response: false }.serialize(&mut ping, version).unwrap();
        handle_packet(&session, &mut handler, NetworkStackLatencyPacket::packet_id(), ping.freeze(), &policy).await;
        assert_eq!(session.world_name(), "pong");
        assert!(session.take_sent::<SetPlayerGameTypePacket>().is_empty());

        go_on.send(()).unwrap();
        session.wait_for_event_loop().await;
        assert_eq!(session.take_sent::<SetPlayerGameTypePacket>().len(), 1);
    }
}
