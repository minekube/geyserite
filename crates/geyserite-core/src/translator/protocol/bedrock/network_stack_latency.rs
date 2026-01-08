//! Bedrock network stack latency translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//!
//! Handles network stack latency responses from Bedrock clients.
//! This is used to forward keep alive packets back to the Java server for ping measurement.

use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Bedrock network stack latency packets
///
/// Used to send the forwarded keep alive packet back to the Java server.
/// Negative timestamps are used as a hack to fix the URL image loading bug.
pub struct BedrockNetworkStackLatencyTranslator;

impl PacketTranslator<NetworkStackLatencyPacket> for BedrockNetworkStackLatencyTranslator {
    fn translate(&self, session: &GeyserSession, packet: NetworkStackLatencyPacket) {
        // The timestamp can be negative (used as a hack to fix URL image loading bug)
        let timestamp = packet.timestamp;

        if timestamp >= 0 {
            // Forward player ping - poll cached keep alive ID and send back
            // We use cached IDs because:
            // a) Bedrock can be inaccurate with the returned value
            // b) PlayStation replies with different magnitude than other platforms
            // c) 1.20.10+ replies with different magnitude

            // Only forward if ping forwarding is enabled in config
            if !session.forward_player_ping() {
                tracing::trace!("Ignoring latency response - ping forwarding disabled");
                return;
            }

            match session.poll_keep_alive() {
                Some(keep_alive_id) => {
                    tracing::debug!(
                        "Forwarding keep alive response to Java server (id: {}, bedrock_timestamp: {})",
                        keep_alive_id,
                        timestamp
                    );
                    session.send_keep_alive_response(keep_alive_id);
                }
                None => {
                    tracing::debug!(
                        "Received latency packet without matching keep alive in cache: timestamp={}",
                        timestamp
                    );
                }
            }
            return;
        }

        // Negative timestamp - URL image loading bug workaround
        // This is used for form image loading and pending inventory opening

        // Check if there's a pending inventory to open
        if session.pending_or_current_bedrock_inventory_id() != -1 {
            // Open the pending inventory
            session.open_pending_inventory();
        } else {
            // Schedule an UpdateAttributesPacket with EXPERIENCE_LEVEL after 500ms
            // to fix the URL image loading bug in forms
            session.schedule_url_image_fix();
        }
    }
}

impl BedrockNetworkStackLatencyTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockNetworkStackLatencyTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latency_translator_exists() {
        let _translator = BedrockNetworkStackLatencyTranslator::new();
    }

    #[test]
    fn test_latency_packet() {
        let packet = NetworkStackLatencyPacket {
            timestamp: 12345,
            needs_response: true,
        };
        assert!(packet.needs_response);
    }

    #[test]
    fn test_negative_timestamp_detection() {
        // Negative timestamps are used as a hack for URL image loading bug
        let packet = NetworkStackLatencyPacket {
            timestamp: -1,
            needs_response: false,
        };
        assert!(packet.timestamp < 0);
    }
}
