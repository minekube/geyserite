//! Starts a session for every client that connects, and hands it the packets of the client
//!
//! Ported from: org/geysermc/geyser/network/GeyserServerInitializer.java
//! Ported from: org/geysermc/geyser/network/InvalidPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserServerInitializer.java

use std::any::Any;
use std::collections::HashMap;
use std::net::IpAddr;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::nethernet::DisconnectReason;
use bedrock_protocol_rs::network::Connection;
use futures::FutureExt;
use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::handler::{PacketHandler, PacketResult};
use super::protocol::DEFAULT_BEDROCK_PROTOCOL;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;
use crate::session::cache::WaypointCache;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;

const MAX_CONNECTIONS_PER_ADDRESS: usize = 10;

/// How often to look whether a client that says nothing is still there
const CLOSED_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Counts the open connections of every address
#[derive(Clone, Default)]
struct Throttle(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// Counts as a connection as long as it exists
struct Permit {
    throttle: Throttle,
    address: IpAddr,
}

impl Throttle {
    /// Returns nothing if the address has too many connections already
    fn admit(&self, address: IpAddr) -> Option<Permit> {
        let mut connections = self.0.lock();
        let count = connections.entry(address).or_default();
        if *count >= MAX_CONNECTIONS_PER_ADDRESS {
            return None;
        }
        *count += 1;
        Some(Permit { throttle: self.clone(), address })
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut connections = self.throttle.0.lock();
        if let Some(count) = connections.get_mut(&self.address) {
            *count -= 1;
            if *count == 0 {
                connections.remove(&self.address);
            }
        }
    }
}

pub struct ConnectionHandler {
    connections: mpsc::Receiver<Connection>,
    throttle: Throttle,
    privacy_policy: Arc<PrivacyPolicy>,
}

impl ConnectionHandler {
    pub(crate) fn new(connections: mpsc::Receiver<Connection>, privacy_policy: Arc<PrivacyPolicy>) -> Self {
        Self { connections, throttle: Throttle::default(), privacy_policy }
    }

    /// Handles connections until the server stops
    pub async fn run(&mut self) {
        while let Some(connection) = self.connections.recv().await {
            self.start_session(connection).await;
        }
    }

    async fn start_session(&self, connection: Connection) {
        let address = connection.address();
        let Some(permit) = self.throttle.admit(address.ip()) else {
            tracing::warn!("Too many connections from {}", self.privacy_policy.address(address));
            connection.close().await;
            return;
        };

        let inventory_translators = Geyser::instance().inventory_translator_registry().clone();
        let session = Arc::new(GeyserSession::new(connection, DEFAULT_BEDROCK_PROTOCOL, inventory_translators));
        session.set_self_ref(&session);
        WaypointCache::define_styles(&session, Geyser::instance().event_bus());
        #[cfg(feature = "packet-capture")]
        session.init_packet_capture(&Geyser::instance().config().advanced.packet_capture);

        let privacy_policy = self.privacy_policy.clone();
        tokio::spawn(async move {
            handle_client(&session, &privacy_policy).await;
            drop(permit);
        });
    }
}

/// Handles the packets of a client until its connection is closed. That ends the session, too.
async fn handle_client(session: &Arc<GeyserSession>, privacy_policy: &Arc<PrivacyPolicy>) {
    let connection = session.upstream().read().connection();
    let mut handler = PacketHandler::new(session.clone());
    loop {
        let received = tokio::select! {
            received = connection.recv() => received,
            () = closed(&connection) => break,
        };
        match received {
            Ok(packets) => {
                for (id, data) in packets {
                    // A client that has to leave may still send something until it does
                    if !session.is_closed() {
                        handle_packet(session, &mut handler, id, data, privacy_policy).await;
                    }
                }
            }
            Err(_) if connection.is_closed_async().await => break,
            Err(error) => {
                tracing::error!(
                    "Illegal packet from {}: {}",
                    privacy_policy.detail(&session.bedrock_username()),
                    privacy_policy.detail(&error)
                );
                session.disconnect("Invalid packet received!");
            }
        }
    }
    session.disconnect(&end_message(connection.disconnect_reason()));
}

/// Waits until the connection is closed, which a client that is gone doesn't tell
async fn closed(connection: &Connection) {
    while !connection.is_closed_async().await {
        tokio::time::sleep(CLOSED_CHECK_INTERVAL).await;
    }
}

async fn handle_packet(
    session: &GeyserSession,
    handler: &mut PacketHandler,
    id: u32,
    data: bytes::Bytes,
    privacy_policy: &Arc<PrivacyPolicy>,
) {
    let playing = handler.is_playing();
    match AssertUnwindSafe(handler.handle_packet_raw(id, data)).catch_unwind().await {
        Ok(PacketResult::Handled | PacketResult::Unhandled) => {}
        Ok(PacketResult::Disconnect) => {
            tracing::error!("Illegal packet from {}", privacy_policy.detail(&session.bedrock_username()));
            session.disconnect("Invalid packet received!");
        }
        // A packet that can't be translated is lost, but the game goes on
        Err(panic) if playing => tracing::error!(
            "{} {}",
            GeyserLocale::get_locale_string_log_args(
                "geyser.network.translator.packet.failed",
                &[bedrock_protocol_rs::codec::packet_name(id).unwrap_or("Unknown")]
            ),
            privacy_policy.detail(panic_message(&*panic))
        ),
        Err(panic) => {
            tracing::error!(
                "Exception caught in session of {}: {}",
                privacy_policy.detail(&session.bedrock_username()),
                privacy_policy.detail(panic_message(&*panic))
            );
            session.disconnect("An internal error occurred!");
        }
    }
}

/// Why the client is gone. RakNet doesn't know.
///
/// Ported from: `UpstreamPacketHandler.onDisconnect`
fn end_message(reason: Option<DisconnectReason>) -> String {
    let key = match reason {
        None | Some(DisconnectReason::ClosedByRemotePeer) => "geyser.network.disconnect.closed_by_remote_peer",
        Some(DisconnectReason::ConnectionLost) => "geyser.network.disconnect.timed_out",
        Some(reason) => return format!("{reason:?}"),
    };
    GeyserLocale::get_locale_string_log(key)
}

/// The text of a panic, for the log
fn panic_message(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::DownstreamSession;

    #[test]
    fn an_address_has_only_so_many_connections() {
        let throttle = Throttle::default();
        let address = IpAddr::from([203, 0, 113, 1]);
        let mut permits: Vec<_> = (0..MAX_CONNECTIONS_PER_ADDRESS).map(|_| throttle.admit(address).unwrap()).collect();
        assert!(throttle.admit(address).is_none());
        assert!(throttle.admit(IpAddr::from([203, 0, 113, 2])).is_some());

        permits.pop();
        assert!(throttle.admit(address).is_some());
        drop(permits);
        assert!(throttle.0.lock().is_empty());
    }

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
            async move { handle_client(&session, &Arc::new(PrivacyPolicy::new(false))).await }
        });
        assert!(!downstream.is_closed());
        connection.close().await;
        handling.await.unwrap();
        assert!(session.is_closed());
        assert!(downstream.is_closed());
    }

    #[tokio::test]
    async fn an_illegal_packet_leaves_the_java_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_downstream(downstream.clone());

        let mut handler = PacketHandler::new(session.clone());
        let login = super::super::handler::packet_ids::LOGIN;
        let policy = Arc::new(PrivacyPolicy::new(false));
        handle_packet(&session, &mut handler, login, bytes::Bytes::from_static(&[0]), &policy).await;
        assert!(session.is_closed());
        assert!(downstream.is_closed());
    }
}
