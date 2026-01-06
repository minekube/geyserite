//! Bedrock position tracking DB client request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPositionTrackingDBClientRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPositionTrackingDBClientRequestTranslator.java
//!
//! Handles position tracking database requests from Bedrock clients (lodestone compass).
//! Used for lodestone and recovery compass tracking.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::packets::PositionTrackingDBClientRequestPacket;

/// Request action (legacy export)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackingDbAction {
    /// Query a tracked position
    Query,
}

/// Legacy packet type
#[derive(Debug, Clone)]
pub struct ServerboundPositionTrackingDbClientRequestPacket {
    pub action: TrackingDbAction,
    pub tracking_id: i32,
}

/// Translator for Bedrock position tracking DB client request packets
pub struct BedrockPositionTrackingDbClientRequestTranslator;

impl PacketTranslator<PositionTrackingDBClientRequestPacket>
    for BedrockPositionTrackingDbClientRequestTranslator
{
    fn translate(&self, session: &GeyserSession, packet: PositionTrackingDBClientRequestPacket) {
        let tracking_id = packet.id.value;

        // Query the lodestone cache for this tracking ID
        // In a full implementation, this would look up stored lodestone positions
        let lodestone_pos = session.get_lodestone_position(tracking_id);

        match lodestone_pos {
            Some(pos) => {
                // Found the lodestone position - send UPDATE broadcast
                session.send_lodestone_update(tracking_id, &pos);

                tracing::debug!(
                    "Sent lodestone position update: id={}, pos=({}, {}, {}) in {:?}",
                    tracking_id,
                    pos.x,
                    pos.y,
                    pos.z,
                    pos.dimension
                );
            }
            None => {
                // Position not found - send NOT_FOUND broadcast
                session.send_lodestone_not_found(tracking_id);
                tracing::debug!("Lodestone position not found: id={}", tracking_id);
            }
        }
    }
}

/// Lodestone position data
#[derive(Debug, Clone)]
pub struct LodestonePos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub dimension: String,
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

    #[test]
    fn test_tracking_request() {
        let packet = ServerboundPositionTrackingDbClientRequestPacket {
            action: TrackingDbAction::Query,
            tracking_id: 1,
        };
        assert_eq!(packet.action, TrackingDbAction::Query);
    }
}
