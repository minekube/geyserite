//! Erosion lets us ask the Java server for blocks, instead of caching its chunks
//!
//! The server needs a plugin for this, which answers our `minecraft:register` with a handshake.
//! Without a handshake there is no active handler, and everything here is unused.
//!
//! Ported from: org/geysermc/geyser/erosion/GeyserboundHandshakePacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/GeyserboundHandshakePacketHandler.java

use std::sync::Arc;

use bytes::Bytes;
use parking_lot::RwLock;

use crate::network::unhandled_packets::log_failure;
use crate::session::GeyserSession;

mod cancellation;
mod handler;
pub mod packet;
#[cfg(all(test, unix))]
#[expect(clippy::unwrap_used, reason = "only for tests")]
mod tests;
// Java needs Epoll for this, which only Linux has
#[cfg(any(target_os = "linux", all(test, unix)))]
mod unix_socket;

pub(crate) use cancellation::off_workers;
pub use cancellation::{run, ErosionCancellation};
pub use handler::ActiveHandler;
use packet::{GeyserboundPacket, TransportType};

/// What a session knows about the Erosion plugin of its server
#[derive(Default)]
pub struct Erosion {
    /// `None` while there was no handshake
    handler: RwLock<Option<Arc<ActiveHandler>>>,
}

impl Erosion {
    /// Whether the server answers which blocks there are. Our own chunk cache is empty then.
    pub fn is_active(&self) -> bool {
        self.handler.read().is_some()
    }

    pub fn active(&self) -> Option<Arc<ActiveHandler>> {
        self.handler.read().clone()
    }

    /// Cancels everything that waits for the server. Nothing can be looked up any more.
    pub fn close(&self) {
        if let Some(handler) = self.active() {
            handler.close();
        }
    }

    /// Like [`Self::close`], but the server can start again with a handshake
    pub fn reset(&self) {
        let handler = self.handler.write().take();
        if let Some(handler) = handler {
            handler.close();
        }
    }
}

/// Handles a packet of Erosion. Answers and the handshake are handled at once, as a task can wait for them. The
/// others wait for their turn as the bytes they are: once it is read, NBT takes about 56 times as much memory.
pub fn receive(session: &GeyserSession, data: Bytes) {
    if GeyserboundPacket::is_answer(&data) {
        read(session, data);
    } else {
        session.execute_packet_in_event_loop(data.len(), move |session| read(session, data));
    }
}

fn read(session: &GeyserSession, data: Bytes) {
    let packet = match GeyserboundPacket::decode(data) {
        Ok(packet) => packet,
        Err(error) => return log_failure(session, "of Erosion", error),
    };
    match (session.erosion().active(), packet) {
        (Some(handler), packet) => handler.handle(session, packet),
        (None, GeyserboundPacket::Handshake { transport, .. }) => handshake(session, transport),
        (None, packet) => {
            log_failure(session, "of Erosion", format_args!("Illegal packet sent from backend server! {packet:?}"));
        }
    }
}

fn handshake(session: &GeyserSession, transport: TransportType) {
    if session.origin().is_some() {
        // Its positions are other ones, and without a chunk cache there would be no chunks to send again
        tracing::debug!("Erosion is not used together with fix-distance-jitter or show-tall-worlds");
        return;
    }
    let Some(session_arc) = session.get_arc() else {
        tracing::error!("Erosion can't be used before the session is set up");
        return;
    };
    let handler = match transport {
        TransportType::Tcp => {
            let handler = Arc::new(ActiveHandler::over_plugin_messages());
            handler.initialize(session);
            handler
        }
        #[cfg(any(target_os = "linux", all(test, unix)))]
        TransportType::UnixDomain(path) => match unix_socket::create_client(&session_arc, &path) {
            Ok(handler) => handler,
            Err(error) => {
                tracing::error!("Could not connect to the Unix socket of Erosion: {error}");
                return;
            }
        },
        #[cfg(not(any(target_os = "linux", all(test, unix))))]
        TransportType::UnixDomain(_) => {
            const REASON: &str = "Erosion configurations using Unix socket handling are not \
                                  supported on this hardware!";
            session_arc.telemetry().ends_because(crate::telemetry::EndReason::ServerError);
            session_arc.disconnect(REASON);
            return;
        }
    };
    *session.erosion().handler.write() = Some(handler);
    if session.is_closed() {
        // It was closed in the meantime, without knowing the new handler
        session.erosion().close();
    }
    session.ensure_in_event_loop(|session| session.chunk_cache().write().clear());
}
