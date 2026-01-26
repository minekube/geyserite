//! Java keep alive translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaKeepAliveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaKeepAliveTranslator.java
//!
//! Used to forward the keep alive packet to the client in order to get back a reliable ping.
//! Updated in upstream commit 531221321 to use callback-based approach.

use geyserite_protocol_java::packets::clientbound::ClientboundKeepAlivePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java keep alive packets
///
/// When ping forwarding is enabled, sends a NetworkStackLatencyPacket to the
/// Bedrock client with a callback that responds to the Java server when
/// the client replies.
pub struct JavaKeepAliveTranslator;

impl PacketTranslator<ClientboundKeepAlivePacket> for JavaKeepAliveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundKeepAlivePacket) {
        let java_id = packet.id;

        // Check if ping forwarding is enabled in config
        if session.forward_player_ping() {
            tracing::debug!(
                "Forwarding keep alive to Bedrock (id: {})",
                java_id
            );

            // Clone session for the callback
            let session_for_callback = session.get_arc();

            // ClientboundKeepAlivePackets are async, hence we won't add additional delay
            // ensuring it's sent in the event loop would add
            session.send_network_latency_stack_packet(java_id, false, move || {
                if let Some(sess) = session_for_callback {
                    sess.send_keep_alive_response(java_id);
                }
            });
        } else {
            // When ping forwarding is disabled, respond immediately to the Java server
            // This is required to prevent timeout disconnection
            tracing::trace!("Responding to keep alive immediately (id: {})", java_id);
            session.send_keep_alive_response(java_id);
        }
    }
}
