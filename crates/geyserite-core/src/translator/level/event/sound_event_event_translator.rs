//! Sound event level event translator
//!
//! Ported from: org/geysermc/geyser/translator/level/event/SoundEventEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/SoundEventEventTranslator.java

use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::LevelSoundEventPacket;
use bedrock_protocol_rs::types::Vector3f;

/// Sound event translator using Bedrock sound event IDs
#[derive(Debug, Clone)]
pub struct SoundEventEventTranslator {
    /// The Bedrock sound event ID
    sound_event: u32,
    /// Sound identifier string
    identifier: String,
    /// Extra data for the sound
    extra_data: i32,
}

impl SoundEventEventTranslator {
    /// Creates a new sound event translator
    pub fn new(sound_event: u32, identifier: String, extra_data: i32) -> Self {
        Self {
            sound_event,
            identifier,
            extra_data,
        }
    }

    /// Gets the sound event
    pub fn sound_event(&self) -> u32 {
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

    /// Translates a level event with position to a level sound event packet
    pub fn translate(&self, session: &mut GeyserSession, pos_x: i32, pos_y: i32, pos_z: i32, is_broadcast: bool) {
        let position = Vector3f::new(
            pos_x as f32 + 0.5,
            pos_y as f32 + 0.5,
            pos_z as f32 + 0.5,
        );

        let mut level_sound_event = LevelSoundEventPacket::new(self.sound_event, position)
            .with_identifier(self.identifier.clone())
            .with_extra_data(self.extra_data);
        level_sound_event.relative_volume_disabled = is_broadcast;
        level_sound_event.baby_sound = false;

        session.send_packet(&level_sound_event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::packet::level_sound_event::sound_events;

    #[test]
    fn test_translator_creation() {
        let translator = SoundEventEventTranslator::new(
            sound_events::BREAK,
            "minecraft:stone".to_string(),
            0,
        );

        assert_eq!(translator.sound_event(), sound_events::BREAK);
        assert_eq!(translator.identifier(), "minecraft:stone");
        assert_eq!(translator.extra_data(), 0);
    }
}
