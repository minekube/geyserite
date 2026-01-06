//! Bedrock network stack latency translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//!
//! Handles network stack latency responses from Bedrock clients.
//! This is used to forward keep alive packets back to the Java server for ping measurement.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::packets::NetworkStackLatencyPacket;

/// Translator for Bedrock network stack latency packets
///
/// Used to send the forwarded keep alive packet back to the Java server.
/// Negative timestamps are used as a hack to fix the URL image loading bug.
pub struct BedrockNetworkStackLatencyTranslator;

impl PacketTranslator<NetworkStackLatencyPacket> for BedrockNetworkStackLatencyTranslator {
    fn translate(&self, session: &GeyserSession, packet: NetworkStackLatencyPacket) {
        // The timestamp is u64 but we need to treat it as i64 for negative check
        // Negative timestamps (when cast from i64) are used as hack to fix URL image loading bug
        let timestamp = packet.creation_time as i64;

        if timestamp >= 0 {
            // Forward player ping - poll cached keep alive ID and send back
            // We use cached IDs because:
            // a) Bedrock can be inaccurate with the returned value
            // b) PlayStation replies with different magnitude than other platforms
            // c) 1.20.10+ replies with different magnitude

            // TODO: Check if forward_player_ping config is enabled
            // For now, always forward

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
        if session.pending_bedrock_inventory_id() != -1 {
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
            creation_time: 12345,
            is_from_server: true,
        };
        assert!(packet.is_from_server);
    }

    #[test]
    fn test_negative_timestamp_detection() {
        // u64::MAX - 1 represents -1 when cast to i64
        let packet = NetworkStackLatencyPacket {
            creation_time: u64::MAX,
            is_from_server: false,
        };
        assert!((packet.creation_time as i64) < 0);
    }
}
