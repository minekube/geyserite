//! Sound event level event translator
//!
//! Ported from: org/geysermc/geyser/translator/level/event/SoundEventEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/SoundEventEventTranslator.java

use crate::session::GeyserSession;
use bedrockrs_proto::packets::LevelSoundEventPacket;
use bedrockrs_proto_core::types::enums::SoundEvent;
use bedrockrs_proto_core::types::Vec3;
use geyserite_protocol_java::packet::ingame::clientbound::level::ClientboundLevelEventPacket;

/// Sound event translator using Bedrock SoundEvent enum
#[derive(Debug, Clone)]
pub struct SoundEventEventTranslator {
    /// The Bedrock sound event
    sound_event: SoundEvent,
    /// Sound identifier string
    identifier: String,
    /// Extra data for the sound
    extra_data: i32,
}

impl SoundEventEventTranslator {
    /// Creates a new sound event translator
    pub fn new(sound_event: SoundEvent, identifier: String, extra_data: i32) -> Self {
        Self {
            sound_event,
            identifier,
            extra_data,
        }
    }

    /// Gets the sound event
    pub fn sound_event(&self) -> SoundEvent {
        self.sound_event
    }

    /// Gets the identifier
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Gets the extra data
    pub fn extra_data(&self) -> i32 {
        self.extra_data
    }

    /// Translates a level event packet to a level sound event packet
    pub fn translate(&self, session: &mut GeyserSession, packet: &ClientboundLevelEventPacket) {
        let mut level_sound_event = LevelSoundEventPacket::new();
        level_sound_event.sound = self.sound_event;
        level_sound_event.identifier = self.identifier.clone();
        level_sound_event.extra_data = self.extra_data;
        level_sound_event.relative_volume_disabled = packet.is_broadcast();

        let pos = packet.position();
        level_sound_event.position = Vec3 {
            x: pos.x as f32 + 0.5,
            y: pos.y as f32 + 0.5,
            z: pos.z as f32 + 0.5,
        };

        level_sound_event.baby_sound = false;

        session.send_upstream_packet(level_sound_event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translator_creation() {
        let translator = SoundEventEventTranslator::new(
            SoundEvent::Break,
            "minecraft:stone".to_string(),
            0,
        );

        assert_eq!(translator.sound_event(), SoundEvent::Break);
        assert_eq!(translator.identifier(), "minecraft:stone");
        assert_eq!(translator.extra_data(), 0);
    }
}
