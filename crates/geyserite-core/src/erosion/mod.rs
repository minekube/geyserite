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

use crate::session::GeyserSession;

mod event_loop;
mod handler;
pub mod packet;
#[cfg(all(test, unix))]
mod tests;
// Java needs Epoll for this, which only Linux has
#[cfg(any(target_os = "linux", all(test, unix)))]
mod unix_socket;

pub use event_loop::{execute, handle_game_packet, run, run_packet, ErosionCancellation};
pub use handler::ActiveHandler;
use packet::{GeyserboundPacket, TransportType};

/// What a session knows about the Erosion plugin of its server
#[derive(Default)]
pub struct Erosion {
    /// `None` while there was no handshake
    handler: RwLock<Option<Arc<ActiveHandler>>>,
    event_loop: event_loop::EventLoop,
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

/// Handles a plugin message of Erosion
pub fn receive(session: &GeyserSession, data: Bytes) {
    let packet = match GeyserboundPacket::decode(data) {
        Ok(packet) => packet,
        Err(error) => {
            tracing::error!("Could not read an Erosion packet: {error}");
            return;
        }
    };
    match (session.erosion().active(), packet) {
        (Some(handler), packet) => handler.handle(session, packet),
        (None, GeyserboundPacket::Handshake { transport, .. }) => handshake(session, transport),
        (None, packet) => {
            tracing::warn!("Illegal packet sent from backend server! {packet:?}");
        }
    }
}

fn handshake(session: &GeyserSession, transport: TransportType) {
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
            tokio::spawn(async move { session_arc.close(REASON).await });
            return;
        }
    };
    session.erosion().event_loop.start(&session_arc);
    *session.erosion().handler.write() = Some(handler);
    if session.is_closed() {
        // It was closed in the meantime, without knowing the new handler
        session.erosion().close();
    }
    execute(session, |session| session.chunk_cache().write().clear());
}
