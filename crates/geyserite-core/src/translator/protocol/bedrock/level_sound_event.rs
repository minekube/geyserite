//! Bedrock level sound event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//!
//! Handles level sound events from Bedrock clients.
//! Most sounds are server→client, but the client sends attack sounds
//! which we use to trigger cooldown display, and hit sounds which can be used
//! to interact with lecterns in survival mode.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::enums::LevelSoundEventType;
use bedrockrs_proto::v786::packets::LevelSoundEventPacket;
use bedrockrs_proto::v786::GamePackets;

/// Translator for Bedrock level sound event packets
pub struct BedrockLevelSoundEventTranslator;

impl PacketTranslator<LevelSoundEventPacket> for BedrockLevelSoundEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: LevelSoundEventPacket) {
        // Resend the packet back to the client for sound feedback
        // This ensures the client hears their own sounds (attack, hit, etc.)
        session.queue_upstream_packet(GamePackets::LevelSoundEvent(packet.clone()));

        match packet.event_id {
            LevelSoundEventType::AttackNoDamage
            | LevelSoundEventType::Attack
            | LevelSoundEventType::AttackStrong => {
                // Send attack cooldown to the Bedrock client
                // Bedrock doesn't natively support attack cooldown, so we fake it
                // by sending a cooldown packet when the client attacks
                session.send_attack_cooldown();
                tracing::trace!("Attack sound - sending cooldown");
            }
            LevelSoundEventType::Hit => {
                // HIT sound can be used to interact with lecterns in survival mode
                // since Bedrock 1.20.70. Check if hitting a lectern with a book.
                let x = packet.position.x as i32;
                let y = packet.position.y as i32;
                let z = packet.position.z as i32;

                // In a full implementation, we would:
                // 1. Get the block at position
                // 2. Check if it's a lectern with HAS_BOOK property = true
                // 3. If so, set droppingLecternBook = true
                // 4. Send ServerboundUseItemOnPacket with Direction::Down
                //
                // For now, we log this event for future implementation
                tracing::trace!(
                    "Hit sound at ({}, {}, {}) - could be lectern interaction",
                    x, y, z
                );

                // TODO: Implement lectern book retrieval
                // if session.world_manager().block_at(x, y, z).has_book() {
                //     session.set_dropping_lectern_book(true);
                //     session.use_item_on(Hand::MainHand, x, y, z, Direction::Down, 0.0, 0.0, 0.0);
                // }
            }
            _ => {
                // Other sounds are just echoed back for feedback
                tracing::trace!(
                    "Level sound {:?} at ({}, {}, {})",
                    packet.event_id,
                    packet.position.x,
                    packet.position.y,
                    packet.position.z
                );
            }
        }
    }
}

impl BedrockLevelSoundEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockLevelSoundEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_sound_event_translator_exists() {
        let _translator = BedrockLevelSoundEventTranslator::new();
    }
}
