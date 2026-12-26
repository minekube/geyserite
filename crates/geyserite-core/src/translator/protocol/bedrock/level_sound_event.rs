//! Bedrock level sound event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//!
//! Handles level sound events from Bedrock clients.
//! Most sounds are server->client, but the client sends attack sounds
//! which we use to trigger cooldown display.
//!
//! Lectern book retrieval no longer lives here (upstream removed it from this translator) - it's
//! handled by `BlockBreakHandler::test_for_lectern` via `PlayerAuthInputPacket.player_actions`.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::{LevelSoundEventPacket, sound_events};

/// Translator for Bedrock level sound event packets
pub struct BedrockLevelSoundEventTranslator;

impl PacketTranslator<LevelSoundEventPacket> for BedrockLevelSoundEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: LevelSoundEventPacket) {
        // Resend the packet back to the client for sound feedback
        // This ensures the client hears their own sounds (attack, hit, etc.)
        session.send_packet(&packet);

        match packet.sound {
            sound_events::ATTACK_NODAMAGE
            | sound_events::ATTACK
            | sound_events::ATTACK_STRONG => {
                // Send attack cooldown to the Bedrock client
                // Bedrock doesn't natively support attack cooldown, so we fake it
                // by sending a cooldown packet when the client attacks
                session.send_attack_cooldown();
                tracing::trace!("Attack sound - sending cooldown");
            }
            _ => {
                // Other sounds are just echoed back for feedback
                tracing::trace!(
                    "Level sound {} at ({}, {}, {})",
                    packet.sound,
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

    #[tokio::test]
    async fn sounds_come_back_and_attacks_start_the_cooldown() {
        let session = GeyserSession::for_test().await;
        for (sound, attack) in [(sound_events::STEP, false), (sound_events::ATTACK_NODAMAGE, true)] {
            BedrockLevelSoundEventTranslator.translate(&session, LevelSoundEventPacket { sound, ..Default::default() });
            let sent = session.take_sent::<LevelSoundEventPacket>();
            assert_eq!(sent.iter().map(|packet| packet.sound).collect::<Vec<_>>(), [sound]);
            assert_eq!(session.last_hit_time().is_some(), attack);
        }
    }
}
