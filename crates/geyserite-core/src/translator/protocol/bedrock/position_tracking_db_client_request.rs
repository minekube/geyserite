//! Bedrock position tracking DB client request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPositionTrackingDBClientRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPositionTrackingDBClientRequestTranslator.java
//!
//! Handles position tracking database requests from Bedrock clients (lodestone compass).
//! Used for lodestone and recovery compass tracking.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::PositionTrackingDBClientRequestPacket;

/// Translator for Bedrock position tracking DB client request packets
///
/// When a Bedrock client wants to find a lodestone compass position,
/// it sends a PositionTrackingDBClientRequestPacket with a tracking ID.
/// We look up the position in the lodestone cache and respond with either
/// an UPDATE (position found) or NOT_FOUND broadcast packet.
pub struct BedrockPositionTrackingDbClientRequestTranslator;

impl PacketTranslator<PositionTrackingDBClientRequestPacket>
    for BedrockPositionTrackingDbClientRequestTranslator
{
    fn translate(&self, session: &GeyserSession, packet: PositionTrackingDBClientRequestPacket) {
        let tracking_id = packet.tracking_id;

        // Query the lodestone cache for this tracking ID
        let lodestone_pos = session.get_lodestone_position(tracking_id);

        match lodestone_pos {
            Some(pos) => {
                // Found the lodestone position - send UPDATE broadcast
                session.send_lodestone_update(tracking_id, &pos);
            }
            None => {
                // Position not found - send NOT_FOUND broadcast
                session.send_lodestone_not_found(tracking_id);
            }
        }
    }
}

impl BedrockPositionTrackingDbClientRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockPositionTrackingDbClientRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::packet::PositionTrackingAction;

    #[test]
    fn test_packet_creation() {
        let packet = PositionTrackingDBClientRequestPacket::new(123);
        assert_eq!(packet.action, PositionTrackingAction::Query);
        assert_eq!(packet.tracking_id, 123);
    }
}
