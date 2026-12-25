//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockDestructionTranslator.java

use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::{BlockBreakStage, ClientboundBlockDestructionPacket};

use crate::session::cache::DestructionProgress;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::block_utils::{self, BlockPos};

/// The progress of a whole block. The client adds the rate to it in every tick.
const WHOLE_BLOCK: i32 = 65535;

/// Shows how far another player is with breaking a block
pub struct JavaBlockDestructionTranslator;

impl PacketTranslator<ClientboundBlockDestructionPacket> for JavaBlockDestructionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockDestructionPacket) {
        let position = (packet.position.x, packet.position.y, packet.position.z);
        let handler = session.block_break_handler();
        if packet.stage == BlockBreakStage::Reset {
            handler.remove_destruction_progress(position);
            let position = BlockPos::new(position.0, position.1, position.2);
            block_utils::send_bedrock_stop_block_break(session, position);
            return;
        }

        let Some((event, progress)) = next_progress(
            handler.destruction_progress(position),
            packet.stage,
            session.client_ticks(),
        ) else {
            return;
        };
        handler.put_destruction_progress(position, progress);
        let position = Vector3f::new(position.0 as f32, position.1 as f32, position.2 as f32);
        session.send_packet(&LevelEventPacket::new(event, position, progress.rate));
    }
}

/// Java only sends the stage the block is in, but Bedrock wants to know how fast it breaks. So we
/// estimate that from the time between two stages.
///
/// Returns `None` if there is nothing new.
fn next_progress(
    last: Option<DestructionProgress>,
    stage: BlockBreakStage,
    tick: u64,
) -> Option<(i32, DestructionProgress)> {
    let stages_since = last.map(|last| stage.ordinal() - last.stage.ordinal());
    let (Some(last), Some(stages_since @ 0..)) = (last, stages_since) else {
        // Takes five minutes. The next stage will correct it.
        let rate = WHOLE_BLOCK / 6000;
        let progress = DestructionProgress { tick, stage, displayed_progress: 0.0, rate };
        return Some((level_events::BLOCK_START_BREAK, progress));
    };
    if stages_since == 0 {
        return None;
    }

    let whole_block = WHOLE_BLOCK as f64;
    let ticks_since = tick.saturating_sub(last.tick) as f64;
    let displayed_progress =
        (last.displayed_progress + last.rate as f64 * ticks_since / whole_block).clamp(0.0, 1.0);
    let ticks_per_stage = (ticks_since / stages_since as f64).max(1.0);
    // The client should be where Java is when the next stage comes
    let next_progress = ((stage.ordinal() + 1) as f64 / 10.0).min(1.0);
    let rate = ((next_progress - displayed_progress) * whole_block / ticks_per_stage)
        .ceil()
        .clamp(0.0, whole_block) as i32;
    let progress = DestructionProgress { tick, stage, displayed_progress, rate };
    Some((level_events::BLOCK_UPDATE_BREAK, progress))
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::packets::BlockPos;

    use super::*;

    /// The event and its data, which the client gets for the stage in this tick
    fn update(session: &GeyserSession, tick: u64, stage: u8) -> Option<(i32, i32)> {
        session.set_client_ticks(tick);
        let packet = ClientboundBlockDestructionPacket {
            entity_id: 5,
            position: BlockPos::new(1, 64, -2),
            stage: BlockBreakStage::from_id(stage),
        };
        JavaBlockDestructionTranslator.translate(session, packet);
        let sent = session.take_sent::<LevelEventPacket>();
        assert!(sent.len() < 2);
        sent.first().map(|packet| {
            assert_eq!(packet.position, Vector3f::new(1.0, 64.0, -2.0));
            (packet.event_type, packet.data)
        })
    }

    #[tokio::test]
    async fn the_rate_follows_the_stages_of_java() {
        let session = GeyserSession::for_test().await;
        assert_eq!(update(&session, 100, 0), Some((level_events::BLOCK_START_BREAK, 10)));
        assert_eq!(update(&session, 102, 0), None, "nothing new");

        // One stage in 4 ticks. The client shows 40 of 65535 and has to be at 20 % in 4 ticks.
        let rate = ((0.2_f64 * 65535.0 - 40.0) / 4.0).ceil() as i32;
        assert_eq!(update(&session, 104, 1), Some((level_events::BLOCK_UPDATE_BREAK, rate)));
        // Two stages in 4 ticks
        let shown = 40.0 + rate as f64 * 4.0;
        let rate = ((0.4_f64 * 65535.0 - shown) / 2.0).ceil() as i32;
        assert_eq!(update(&session, 108, 3), Some((level_events::BLOCK_UPDATE_BREAK, rate)));
        // The client is further than the next stage, so it has to wait
        assert_eq!(update(&session, 118, 4), Some((level_events::BLOCK_UPDATE_BREAK, 0)));
    }

    #[tokio::test]
    async fn stages_in_the_same_tick_take_a_tick() {
        let session = GeyserSession::for_test().await;
        update(&session, 5, 0);
        assert_eq!(update(&session, 5, 9), Some((level_events::BLOCK_UPDATE_BREAK, 65535)));
    }

    #[tokio::test]
    async fn another_player_starts_again() {
        let session = GeyserSession::for_test().await;
        update(&session, 5, 0);
        update(&session, 9, 4);
        assert_eq!(update(&session, 13, 2), Some((level_events::BLOCK_START_BREAK, 10)));

        assert_eq!(update(&session, 14, 10), Some((level_events::BLOCK_STOP_BREAK, 0)));
        assert_eq!(update(&session, 15, 6), Some((level_events::BLOCK_START_BREAK, 10)));
    }
}
