//! Java block destruction translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//!
//! This translator handles block breaking animations from other players.
//! When a player is breaking a block, the server sends destruction stage updates.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{BlockBreakStage, ClientboundBlockDestructionPacket};

/// Bedrock level event types for block breaking
mod level_event {
    /// Start breaking a block
    pub const BLOCK_START_BREAK: i32 = 3600;
    /// Stop breaking a block
    pub const BLOCK_STOP_BREAK: i32 = 3601;
    /// Update block break progress
    pub const BLOCK_UPDATE_BREAK: i32 = 3602;
}

/// Translator for Java block destruction packets
pub struct JavaBlockDestructionTranslator;

impl PacketTranslator<ClientboundBlockDestructionPacket> for JavaBlockDestructionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockDestructionPacket) {
        use bedrock_protocol_rs::packet::{LevelEventPacket};
        use bedrock_protocol_rs::types::Vector3f;

        let position = Vector3f::new(
            packet.position.x as f32,
            packet.position.y as f32,
            packet.position.z as f32,
        );

        if packet.stage == BlockBreakStage::Reset {
            // Stop the break animation
            let stop_packet = LevelEventPacket::new(level_event::BLOCK_STOP_BREAK, position, 0);
            session.send_packet(&stop_packet);
            return;
        }

        let stage = packet.stage.ordinal();
        if stage < 0 {
            return; // Reset was already handled above
        }

        // Calculate break speed for Bedrock
        // Bedrock expects a total time in the data field
        // The formula is: 65535 / (totalTicks)
        // We estimate based on remaining stages and a default speed
        let remaining_stages = 10 - stage;
        let ticks_per_stage = 3; // Rough estimate for average block
        let total_remaining_ticks = remaining_stages * ticks_per_stage;
        let break_time = if total_remaining_ticks > 0 {
            65535 / total_remaining_ticks.max(1)
        } else {
            65535 // Very fast (nearly instant)
        };

        // For the first stage, start breaking
        let (event_type, event_data) = if stage == 0 {
            (level_event::BLOCK_START_BREAK, break_time)
        } else {
            (level_event::BLOCK_UPDATE_BREAK, break_time)
        };

        let level_event_packet = LevelEventPacket::new(event_type, position, event_data);
        session.send_packet(&level_event_packet);

        tracing::trace!(
            "Block destruction at ({}, {}, {}): stage {} -> event {}",
            packet.position.x,
            packet.position.y,
            packet.position.z,
            stage,
            event_type
        );
    }
}

impl JavaBlockDestructionTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockDestructionTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::packets::BlockPos;

    #[test]
    fn test_block_break_stage() {
        assert_eq!(BlockBreakStage::from_id(0), BlockBreakStage::Stage1);
        assert_eq!(BlockBreakStage::from_id(5), BlockBreakStage::Stage6);
        assert_eq!(BlockBreakStage::from_id(9), BlockBreakStage::Stage10);
        assert_eq!(BlockBreakStage::from_id(10), BlockBreakStage::Reset);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundBlockDestructionPacket {
            entity_id: 123,
            position: BlockPos::new(100, 64, 200),
            stage: BlockBreakStage::Stage4,
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.stage.ordinal(), 3);
    }
}
