//! Sends the edits of a book, but at most once per second
//!
//! Ported from: org/geysermc/geyser/session/cache/BookEditCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BookEditCache.java
//!
//! Bedrock sends far more updates than Java, and servers such as Spigot kick for that.

use std::time::Duration;

use geyserite_protocol_java::packets::serverbound::ServerboundEditBookPacket;
use parking_lot::Mutex;
use tokio::time::Instant;

use crate::session::GeyserSession;
use crate::translator::inventory::RequestInfo;

#[derive(Default)]
pub struct BookEditCache {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The last edit contains all pages, so that the ones before don't matter
    packet: Option<ServerboundEditBookPacket>,
    last_update: Option<Instant>,
}

impl BookEditCache {
    pub fn set_packet(&self, packet: ServerboundEditBookPacket) {
        self.state.lock().packet = Some(packet);
    }

    /// Sends the edit that is waiting, if the server allows one again
    pub fn check_for_send(&self, session: &GeyserSession) {
        let mut state = self.state.lock();
        if state.last_update.is_some_and(|time| time.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let Some(packet) = state.packet.take() else { return };
        // Shouldn't happen if we catch all interactions
        let item = session.player_inventory().read().item_in_hand().clone();
        if session.identifier(&item).as_deref() != Some("minecraft:writable_book") {
            return;
        }
        state.last_update = Some(Instant::now());
        drop(state);
        session.send_java(ServerboundEditBookPacket::PACKET_ID, |buf| packet.encode(buf));
    }
}
