//! Java block destruction translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java
//!
//! This translator handles block breaking animations from other players. Java only reports a
//! *stage* (0-9, or a RESET), not a total destruction time, so Bedrock's expected "total time"
//! is estimated from the client ticks elapsed between successive stage updates for the same
//! position (cached in `session.block_break_handler()`'s `destruction_stage_cache`).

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

/// Estimates the Bedrock level-event type and "total destruction time" data value for a
/// non-RESET stage update, mirroring `JavaBlockDestructionTranslator.translate`'s exact
/// arithmetic. `last_update` is `(last_client_tick, last_stage_ordinal)` from the destruction
/// stage cache, if present; `current_tick`/`stage_ordinal` describe the just-received update.
fn estimate_break_event(
    last_update: Option<(u64, i32)>,
    current_tick: u64,
    stage_ordinal: i32,
) -> (i32, i32) {
    match last_update {
        None => (level_event::BLOCK_START_BREAK, 65535 / 6000),
        Some((last_tick, last_stage_ordinal)) => {
            let ticks_since = current_tick.saturating_sub(last_tick) as i32;
            let stages_since = stage_ordinal - last_stage_ordinal;
            let ticks_per_stage = if stages_since == 0 {
                ticks_since
            } else {
                ticks_since / stages_since
            };
            let remaining_stages = 10 - stage_ordinal;

            let data = 65535 / remaining_stages.max(1) * ticks_per_stage.max(1);
            (level_event::BLOCK_UPDATE_BREAK, data)
        }
    }
}

/// Translator for Java block destruction packets
pub struct JavaBlockDestructionTranslator;

impl PacketTranslator<ClientboundBlockDestructionPacket> for JavaBlockDestructionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockDestructionPacket) {
        use bedrock_protocol_rs::packet::LevelEventPacket;
        use bedrock_protocol_rs::types::Vector3f;

        let position = Vector3f::new(
            packet.position.x as f32,
            packet.position.y as f32,
            packet.position.z as f32,
        );
        let pos = (packet.position.x, packet.position.y, packet.position.z);

        if packet.stage == BlockBreakStage::Reset {
            // Invalidate the position now that it's not being broken anymore.
            session
                .block_break_handler()
                .invalidate_destruction_stage(&pos);
            let stop_packet = LevelEventPacket::new(level_event::BLOCK_STOP_BREAK, position, 0);
            session.send_packet(&stop_packet);
            return;
        }

        // Bedrock wants a total destruction time, not a stage - so we estimate!
        // First: check if we know when the last packet for this position was sent - we'll use
        // that for our estimation.
        let last_update = session
            .block_break_handler()
            .get_destruction_stage(&pos)
            .map(|entry| (entry.client_tick, cache_stage_ordinal(entry.stage)));

        let (event_type, event_data) =
            estimate_break_event(last_update, session.client_ticks(), packet.stage.ordinal());

        session
            .block_break_handler()
            .cache_destruction_stage(
                pos,
                packet.entity_id as i64,
                cache_stage_from_ordinal(packet.stage.ordinal()),
                session.client_ticks(),
            );

        let level_event_packet = LevelEventPacket::new(event_type, position, event_data);
        session.send_packet(&level_event_packet);

        tracing::trace!(
            "Block destruction at ({}, {}, {}): stage {} -> event {}",
            packet.position.x,
            packet.position.y,
            packet.position.z,
            packet.stage.ordinal(),
            event_type
        );
    }
}

/// Converts the session cache's `BlockBreakStage` (used only for the `destruction_stage_cache`
/// storage type) back to a plain ordinal, mirroring Java's `Pair<Long, BlockBreakStage>`
/// comparison (`stage.compareTo(lastUpdate.second())`, i.e. an ordinal difference).
fn cache_stage_ordinal(stage: crate::session::cache::BlockBreakStage) -> i32 {
    stage.ordinal()
}

/// Converts a packet-layer stage ordinal (0-9) into the session cache's `BlockBreakStage`
/// storage type.
fn cache_stage_from_ordinal(ordinal: i32) -> crate::session::cache::BlockBreakStage {
    crate::session::cache::BlockBreakStage::from_ordinal(ordinal)
        .unwrap_or(crate::session::cache::BlockBreakStage::Stage0)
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

    #[test]
    fn test_estimate_break_event_no_prior_update_starts_slow() {
        // No cached prior stage: Java sends a very long placeholder time, expecting an update
        // soon (65535 / 6000).
        let (event_type, data) = estimate_break_event(None, 100, 0);
        assert_eq!(event_type, level_event::BLOCK_START_BREAK);
        assert_eq!(data, 65535 / 6000);
    }

    #[test]
    fn test_estimate_break_event_uses_tick_delta_between_stages() {
        // Stage 0 was reported at tick 0; stage 1 arrives 4 ticks later at tick 4.
        // ticksPerStage = 4 (1 stage elapsed), remainingStages = 10 - 1 = 9.
        let (event_type, data) = estimate_break_event(Some((0, 0)), 4, 1);
        assert_eq!(event_type, level_event::BLOCK_UPDATE_BREAK);
        assert_eq!(data, 65535 / 9 * 4);
    }

    #[test]
    fn test_estimate_break_event_same_stage_uses_raw_tick_delta() {
        // A repeated update for the same stage (stagesSince == 0) uses ticksSince directly,
        // not divided by zero stages.
        let (event_type, data) = estimate_break_event(Some((10, 3)), 12, 3);
        assert_eq!(event_type, level_event::BLOCK_UPDATE_BREAK);
        let remaining_stages = 10 - 3;
        assert_eq!(data, 65535 / remaining_stages * 2);
    }

    #[test]
    fn test_estimate_break_event_clamps_to_at_least_one_tick_per_stage() {
        // Multiple stages reported in the same tick (ticksSince == 0, stagesSince > 0):
        // ticksPerStage would be 0, clamped to 1.
        let (event_type, data) = estimate_break_event(Some((5, 0)), 5, 3);
        assert_eq!(event_type, level_event::BLOCK_UPDATE_BREAK);
        let remaining_stages = 10 - 3;
        assert_eq!(data, 65535 / remaining_stages);
    }

    #[test]
    fn test_estimate_break_event_last_stage_clamps_remaining_to_one() {
        // Stage 9 (the last real stage before completion) has remainingStages == 1.
        let (event_type, data) = estimate_break_event(Some((0, 8)), 3, 9);
        assert_eq!(event_type, level_event::BLOCK_UPDATE_BREAK);
        assert_eq!(data, 65535 * 3);
    }
}
