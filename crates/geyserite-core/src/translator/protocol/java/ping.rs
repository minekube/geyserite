//! Java ping translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaPingTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaPingTranslator.java
//!
//! Handles the ping packet from Java server by sending a pong response.
//! This packet is the same as keep alive, except it runs on the client's main thread.
//! Updated in upstream commit 531221321 to use callback-based approach.

use geyserite_protocol_java::packets::clientbound::ClientboundPingPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java ping packets
///
/// When ping forwarding is enabled, sends a NetworkStackLatencyPacket to the
/// Bedrock client with a callback that responds to the Java server when
/// the client replies. Otherwise, responds immediately.
pub struct JavaPingTranslator;

impl PacketTranslator<ClientboundPingPacket> for JavaPingTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPingPacket) {
        let id = packet.id;

        // If ping forwarding is disabled, send pong immediately
        if !session.forward_player_ping() {
            tracing::debug!("Received ping from Java server, sending pong immediately (id: {})", id);
            session.send_pong(id);
            return;
        }

        tracing::debug!("Forwarding ping to Bedrock (id: {})", id);

        // Clone session for the callback
        let session_for_callback = session.get_arc();

        // ClientboundPingPackets are sent in sync, hence we ensure they're sent in the event loop
        session.send_network_latency_stack_packet(id as i64, true, move || {
            if let Some(sess) = session_for_callback {
                sess.send_pong(id);
            }
        });
    }
}
