//! Java block destruction translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//!
//! This translator handles block breaking animations from other players.
//! When a player is breaking a block, the server sends destruction stage updates.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Block break stage (0-9, or -1 for reset)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockBreakStage {
    /// Reset the block break animation
    Reset,
    /// Stage 0-9 of block breaking
    Stage(u8),
}

impl BlockBreakStage {
    pub fn from_id(id: i32) -> Self {
        if id < 0 || id > 9 {
            BlockBreakStage::Reset
        } else {
            BlockBreakStage::Stage(id as u8)
        }
    }

    pub fn ordinal(&self) -> i32 {
        match self {
            BlockBreakStage::Reset => -1,
            BlockBreakStage::Stage(s) => *s as i32,
        }
    }
}

/// Java block destruction packet
///
/// Sent when a player is breaking a block to show the break animation to other players.
#[derive(Debug, Clone)]
pub struct ClientboundBlockDestructionPacket {
    /// Entity ID of the player breaking the block
    pub entity_id: i32,
    /// Block position
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Break stage (0-9 for progress, -1 or >9 for reset)
    pub stage: BlockBreakStage,
}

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
        use bedrockrs_proto::v786::packets::LevelEventPacket;
        use bedrockrs_proto::v786::GamePackets;

        let position = vek::Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32);

        if packet.stage == BlockBreakStage::Reset {
            // Stop the break animation
            let stop_packet = LevelEventPacket {
                event_id: level_event::BLOCK_STOP_BREAK,
                position,
                data: 0,
            };
            session.queue_upstream_packet(GamePackets::LevelEvent(stop_packet));
            return;
        }

        let stage = match packet.stage {
            BlockBreakStage::Stage(s) => s as i32,
            BlockBreakStage::Reset => return,
        };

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

        let level_event_packet = LevelEventPacket {
            event_id: event_type,
            position,
            data: event_data,
        };

        session.queue_upstream_packet(GamePackets::LevelEvent(level_event_packet));

        tracing::trace!(
            "Block destruction at ({}, {}, {}): stage {} -> event {}",
            packet.x,
            packet.y,
            packet.z,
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

    #[test]
    fn test_block_break_stage() {
        assert_eq!(BlockBreakStage::from_id(0), BlockBreakStage::Stage(0));
        assert_eq!(BlockBreakStage::from_id(5), BlockBreakStage::Stage(5));
        assert_eq!(BlockBreakStage::from_id(9), BlockBreakStage::Stage(9));
        assert_eq!(BlockBreakStage::from_id(-1), BlockBreakStage::Reset);
        assert_eq!(BlockBreakStage::from_id(10), BlockBreakStage::Reset);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundBlockDestructionPacket {
            entity_id: 123,
            x: 100,
            y: 64,
            z: 200,
            stage: BlockBreakStage::Stage(3),
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.stage.ordinal(), 3);
    }
}
