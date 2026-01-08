//! Java sound entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSoundEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSoundEntityTranslator.java
//!
//! This translator handles sounds played at entity positions.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::play_sound;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::ClientboundSoundEntityPacket;
pub use geyserite_protocol_java::data::{Sound, SoundCategory};

/// Translator for Java sound entity packets
pub struct JavaSoundEntityTranslator;

impl PacketTranslator<ClientboundSoundEntityPacket> for JavaSoundEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSoundEntityPacket) {
        // Get the entity to find its position
        let position = {
            let cache = session.entity_cache().read();
            match cache.get_entity_by_java_id(packet.entity_id) {
                Some(entity) => entity.base().position().to_vek(),
                None => {
                    tracing::trace!("SoundEntity for unknown entity {}", packet.entity_id);
                    return;
                }
            }
        };

        // Use the sound utility to play the sound at the entity's position
        play_sound(
            session,
            &packet.sound,
            position,
            packet.volume,
            packet.pitch,
        );
    }
}

impl JavaSoundEntityTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSoundEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSoundEntityPacket {
            sound: Sound::Custom {
                name: "minecraft:entity.pig.ambient".to_string(),
                range: None,
            },
            category: SoundCategory::Neutral,
            entity_id: 123,
            volume: 1.0,
            pitch: 1.0,
            seed: 12345,
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.category, SoundCategory::Neutral);
    }
}
