//! Java ping translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaPingTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaPingTranslator.java
//!
//! Handles the ping packet from Java server by sending a pong response.
//! This is different from KeepAlive - it's a separate ping/pong mechanism.

use geyserite_protocol_java::packets::clientbound::ClientboundPingPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java ping packets
///
/// When the Java server sends a ping, we respond with a pong containing
/// the same ID. This is used for latency measurement.
pub struct JavaPingTranslator;

impl PacketTranslator<ClientboundPingPacket> for JavaPingTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPingPacket) {
        // Send pong response back to Java server
        tracing::debug!("Received ping from Java server, sending pong (id: {})", packet.id);
        session.send_pong(packet.id);
    }
}
