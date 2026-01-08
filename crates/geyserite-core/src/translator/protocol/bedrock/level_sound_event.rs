//! Bedrock level sound event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/world/BedrockLevelSoundEventTranslator.java
//!
//! Handles level sound events from Bedrock clients.
//! Most sounds are server->client, but the client sends attack sounds
//! which we use to trigger cooldown display, and hit sounds which can be used
//! to interact with lecterns in survival mode.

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
            sound_events::HIT => {
                // HIT sound can be used to interact with lecterns in survival mode
                // since Bedrock 1.20.70. Check if hitting a lectern with a book.
                let x = packet.position.x as i32;
                let y = packet.position.y as i32;
                let z = packet.position.z as i32;

                // Try to retrieve a book from a lectern if the player is hitting one
                session.try_retrieve_lectern_book(x, y, z);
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

    #[test]
    fn test_level_sound_event_translator_exists() {
        let _translator = BedrockLevelSoundEventTranslator::new();
    }
}
