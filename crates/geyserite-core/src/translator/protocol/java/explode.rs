//! Java explode translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java
//!
//! This translator handles explosion effects (TNT, creepers, etc).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::ClientboundExplodePacket;
pub use geyserite_protocol_java::data::{Particle, ParticleData, ParticleType, Sound, BlockParticleInfo, WeightedList};

/// Translator for Java explode packets
pub struct JavaExplodeTranslator;

impl PacketTranslator<ClientboundExplodePacket> for JavaExplodeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundExplodePacket) {
        use bedrock_protocol_rs::packet::{
        LevelEventGenericPacket, SetEntityMotionPacket, level_events,
        };
    use bedrock_protocol_rs::types::Vector3f;

        // Build NBT data for the explosion event
        let nbt = nbtx::Value::Compound(
            [
                ("originX".to_string(), nbtx::Value::Float(packet.center_x as f32)),
                ("originY".to_string(), nbtx::Value::Float(packet.center_y as f32)),
                ("originZ".to_string(), nbtx::Value::Float(packet.center_z as f32)),
            ]
            .into_iter()
            .collect(),
        );

        // Serialize NBT to bytes for the packet (little-endian for Bedrock network)
        let nbt_bytes = match nbtx::to_net_bytes(&nbt) {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::error!("Failed to serialize explosion NBT: {}", e);
                return;
            }
        };

        // Send block explosion particle effect
        let level_event = LevelEventGenericPacket::new(level_events::PARTICLE_BLOCK_EXPLOSION)
            .with_tag(nbt_bytes);
        session.send_packet(&level_event);

        // Note: As of Bedrock 1.21, packet.explosion_particle can be used with
        // JavaLevelParticlesTranslator.createParticle() for custom particle effects.
        // See: JavaExplodeTranslator.java for particle handling in Java Geyser.

        // Play explosion sound
        // Random pitch between 0.56 and 0.84 (Java formula: (1.0 + (rand - rand) * 0.2) * 0.7)
        let mut rng = rand::thread_rng();
        let rand1: f32 = rand::Rng::gen(&mut rng);
        let rand2: f32 = rand::Rng::gen(&mut rng);
        let pitch = (1.0 + (rand1 - rand2) * 0.2) * 0.7;

        // Play explosion sound using LevelSoundEventPacket
        // Note: Java Geyser uses SoundUtils.playSound with packet.explosion_sound for proper
        // sound mapping to Bedrock sound events. Currently uses hardcoded EXPLODE sound.
        let position = Vector3f::new(packet.center_x as f32, packet.center_y as f32, packet.center_z as f32);
        let sound_packet = bedrock_protocol_rs::packet::LevelSoundEventPacket {
            sound: bedrock_protocol_rs::packet::sound_events::EXPLODE,
            position: position.clone(),
            extra_data: -1,
            identifier: ":".to_string(),
            baby_sound: false,
            relative_volume_disabled: false,
            entity_unique_id: 0,
            fire_at_position: None,
        };
        // Note: Bedrock doesn't support custom pitch per sound - the sound plays at normal pitch
        // The pitch calculation is kept for potential future use with a more advanced sound system
        let _ = pitch; // Acknowledge unused but calculated value
        session.send_packet(&sound_packet);

        // Apply knockback to player if present
        if let Some((kx, ky, kz)) = packet.player_knockback {
            use crate::entity::Entity;
            use crate::entity::Vec3f;

            // Get current player motion and add knockback
            let player_entity = session.player_entity();
            let current_motion = player_entity.motion();
            let new_motion = Vec3f::new(
                current_motion.x + kx as f32,
                current_motion.y + ky as f32,
                current_motion.z + kz as f32,
            );

            // Update player entity motion
            player_entity.set_motion(new_motion);

            // Send motion packet to client
            let motion = Vector3f::new(new_motion.x, new_motion.y, new_motion.z);
            let motion_packet = SetEntityMotionPacket::new(player_entity.geyser_id(), motion);
            session.send_packet(&motion_packet);

            tracing::trace!(
                "Applied explosion knockback: ({}, {}, {})",
                kx,
                ky,
                kz
            );
        }

        tracing::trace!(
            "Explosion at ({}, {}, {}) radius {} block_count {}",
            packet.center_x,
            packet.center_y,
            packet.center_z,
            packet.radius,
            packet.block_count
        );
    }
}

impl JavaExplodeTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaExplodeTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundExplodePacket {
            center_x: 100.0,
            center_y: 64.0,
            center_z: 200.0,
            radius: 4.0,
            block_count: 10,
            player_knockback: Some((0.5, 0.3, -0.2)),
            explosion_particle: Particle::new(ParticleType::Explosion),
            explosion_sound: Sound::Builtin(0), // explosion sound
            block_particles: WeightedList::new(),
        };

        assert_eq!(packet.radius, 4.0);
        assert!(packet.player_knockback.is_some());
    }

    #[test]
    fn test_no_knockback() {
        let packet = ClientboundExplodePacket {
            center_x: 0.0,
            center_y: 0.0,
            center_z: 0.0,
            radius: 2.0,
            block_count: 0,
            player_knockback: None,
            explosion_particle: Particle::new(ParticleType::Explosion),
            explosion_sound: Sound::Builtin(0),
            block_particles: WeightedList::new(),
        };

        assert!(packet.player_knockback.is_none());
    }
}
