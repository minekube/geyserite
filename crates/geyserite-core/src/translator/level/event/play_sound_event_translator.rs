//! Play sound level event translator
//!
//! Ported from: org/geysermc/geyser/translator/level/event/PlaySoundEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/PlaySoundEventTranslator.java

use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::PlaySoundPacket;
use bedrock_protocol_rs::types::Vector3f;
use rand::Rng;

/// Play sound event translator with randomized pitch
#[derive(Debug, Clone)]
pub struct PlaySoundEventTranslator {
    /// Sound identifier
    name: String,
    /// Volume multiplier
    volume: f32,
    /// Whether to subtract random values for pitch (enables negative randomness)
    pitch_sub: bool,
    /// Pitch multiplier
    pitch_mul: f32,
    /// Pitch additive offset
    pitch_add: f32,
    /// Whether position is relative to block center
    relative: bool,
}

impl PlaySoundEventTranslator {
    /// Creates a new play sound event translator
    pub fn new(
        name: String,
        volume: f32,
        pitch_sub: bool,
        pitch_mul: f32,
        pitch_add: f32,
        relative: bool,
    ) -> Self {
        Self {
            name,
            volume,
            pitch_sub,
            pitch_mul,
            pitch_add,
            relative,
        }
    }

    /// Gets the sound name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Gets the volume
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Checks if pitch uses subtraction for randomness
    pub fn pitch_sub(&self) -> bool {
        self.pitch_sub
    }

    /// Gets the pitch multiplier
    pub fn pitch_mul(&self) -> f32 {
        self.pitch_mul
    }

    /// Gets the pitch additive offset
    pub fn pitch_add(&self) -> f32 {
        self.pitch_add
    }

    /// Checks if position is relative to block center
    pub fn relative(&self) -> bool {
        self.relative
    }

    /// Translates a level event packet to a play sound packet
    pub fn translate(&self, session: &mut GeyserSession, pos_x: i32, pos_y: i32, pos_z: i32) {
        let mut rng = rand::thread_rng();

        let position = if !self.relative {
            let player_pos = session.player_entity().position();
            Vector3f::new(player_pos.x as f32, player_pos.y as f32, player_pos.z as f32)
        } else {
            Vector3f::new(
                pos_x as f32 + 0.5,
                pos_y as f32 + 0.5,
                pos_z as f32 + 0.5,
            )
        };

        // Replicate Java client randomness
        let pitch = if self.pitch_sub {
            (rng.gen::<f32>() - rng.gen::<f32>()) * self.pitch_mul + self.pitch_add
        } else {
            rng.gen::<f32>() * self.pitch_mul + self.pitch_add
        };

        let play_sound_packet = PlaySoundPacket::new(
            self.name.clone(),
            position,
            self.volume,
            pitch,
        );

        session.send_packet(&play_sound_packet);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translator_creation() {
        let translator = PlaySoundEventTranslator::new(
            "minecraft:block.stone.break".to_string(),
            1.0,
            false,
            0.4,
            0.8,
            true,
        );

        assert_eq!(translator.name(), "minecraft:block.stone.break");
        assert_eq!(translator.volume(), 1.0);
        assert!(!translator.pitch_sub());
        assert_eq!(translator.pitch_mul(), 0.4);
        assert_eq!(translator.pitch_add(), 0.8);
        assert!(translator.relative());
    }
}
