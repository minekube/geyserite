//! Play sound level event translator
//!
//! Ported from: org/geysermc/geyser/translator/level/event/PlaySoundEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/PlaySoundEventTranslator.java

use crate::session::GeyserSession;
use bedrockrs_proto::packets::PlaySoundPacket;
use bedrockrs_proto_core::types::Vec3;
use geyserite_protocol_java::packet::ingame::clientbound::level::ClientboundLevelEventPacket;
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
    pub fn translate(&self, session: &mut GeyserSession, packet: &ClientboundLevelEventPacket) {
        let mut rng = rand::thread_rng();

        let mut play_sound_packet = PlaySoundPacket::new();
        play_sound_packet.sound = self.name.clone();

        play_sound_packet.position = if !self.relative {
            session.player_entity().position()
        } else {
            let pos = packet.position();
            Vec3 {
                x: pos.x as f32 + 0.5,
                y: pos.y as f32 + 0.5,
                z: pos.z as f32 + 0.5,
            }
        };

        play_sound_packet.volume = self.volume;

        // Replicate Java client randomness
        play_sound_packet.pitch = if self.pitch_sub {
            (rng.gen::<f32>() - rng.gen::<f32>()) * self.pitch_mul + self.pitch_add
        } else {
            rng.gen::<f32>() * self.pitch_mul + self.pitch_add
        };

        session.send_upstream_packet(play_sound_packet);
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
