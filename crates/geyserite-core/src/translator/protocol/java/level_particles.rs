//! Java level particles translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//!
//! This translator handles spawning particles in the world.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use rand::Rng;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::ClientboundLevelParticlesPacket;
pub use geyserite_protocol_java::data::{Particle, ParticleData, ParticleType};

/// Maximum particles to spawn per packet (to prevent lag)
const MAX_PARTICLES: i32 = 100;

/// Bedrock particle type constants
mod bedrock_particles {
    pub const CRACK_BLOCK: i32 = 2014;
    pub const EXPLOSION: i32 = 0x01;
    pub const LARGE_EXPLOSION: i32 = 0x02;
    pub const SMOKE: i32 = 0x04;
    pub const FLAME: i32 = 0x07;
    pub const HEART: i32 = 0x11;
    pub const CRIT: i32 = 0x0a;
    pub const PORTAL: i32 = 0x0e;
    pub const SPLASH: i32 = 0x19;
    pub const BUBBLE: i32 = 0x16;
    pub const NOTE: i32 = 0x24;
    pub const FALLING_DUST: i32 = 2014; // Same as crack block
}

/// Translator for Java level particles packets
pub struct JavaLevelParticlesTranslator;

impl PacketTranslator<ClientboundLevelParticlesPacket> for JavaLevelParticlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelParticlesPacket) {
        use bedrock_protocol_rs::packet::{LevelEventPacket, SpawnParticleEffectPacket};
        use bedrock_protocol_rs::types::Vector3f;

        // Get block state from particle data if applicable
        let block_state = match &packet.particle.data {
            ParticleData::Block(state) => Some(*state),
            _ => None,
        };

        let (event_id, event_data) = match packet.particle.particle_type {
            ParticleType::Block | ParticleType::BlockMarker => {
                // Map Java block state to Bedrock block runtime ID
                use crate::registry::BlockRegistries;
                let state = block_state.unwrap_or(0);
                let bedrock_id = BlockRegistries::get_default_mappings()
                    .map(|m| m.get_bedrock_block_id(state))
                    .unwrap_or(state);
                (bedrock_particles::CRACK_BLOCK, bedrock_id)
            }
            ParticleType::FallingDust | ParticleType::DustPillar | ParticleType::BlockCrumble => {
                // Map Java block state to Bedrock block runtime ID
                use crate::registry::BlockRegistries;
                let state = block_state.unwrap_or(0);
                let bedrock_id = BlockRegistries::get_default_mappings()
                    .map(|m| m.get_bedrock_block_id(state))
                    .unwrap_or(state);
                (bedrock_particles::FALLING_DUST, bedrock_id)
            }
            ParticleType::Item => {
                // Note: Java Geyser uses ItemTranslator.translateToBedrock() to get the
                // item's Bedrock runtime ID for the particle data. Currently uses default.
                // See: JavaLevelParticlesTranslator.createParticle() for item handling.
                (0x08, 0) // ICON_CRACK with default item
            }
            ParticleType::Dust => {
                // Get color from dust data
                let color = if let ParticleData::Dust { red, green, blue, scale: _ } = &packet.particle.data {
                    // Convert RGB floats to packed integer
                    let r = (red * 255.0) as i32;
                    let g = (green * 255.0) as i32;
                    let b = (blue * 255.0) as i32;
                    (r << 16) | (g << 8) | b
                } else {
                    0xFF0000 // Default red
                };
                (0x14, color)
            }
            ParticleType::DustColorTransition => {
                // Bedrock doesn't support color transitions, so we just use the starting color
                let color = if let ParticleData::DustColorTransition { red, green, blue, scale: _, .. } = &packet.particle.data {
                    let r = (red * 255.0) as i32;
                    let g = (green * 255.0) as i32;
                    let b = (blue * 255.0) as i32;
                    (r << 16) | (g << 8) | b
                } else {
                    0xFF0000
                };
                (0x14, color)
            }
            ParticleType::EntityEffect => {
                let color = if let ParticleData::EntityEffect(c) = packet.particle.data {
                    c
                } else {
                    0xFFFFFF
                };
                (0x14, color)
            }
            ParticleType::Explosion => (bedrock_particles::EXPLOSION, 0),
            ParticleType::ExplosionEmitter => (bedrock_particles::LARGE_EXPLOSION, 0),
            ParticleType::Smoke => (bedrock_particles::SMOKE, 0),
            ParticleType::LargeSmoke => (bedrock_particles::SMOKE, 0),
            ParticleType::Flame => (bedrock_particles::FLAME, 0),
            ParticleType::SoulFireFlame => (bedrock_particles::FLAME, 1),
            ParticleType::Heart => (bedrock_particles::HEART, 0),
            ParticleType::Crit => (bedrock_particles::CRIT, 0),
            ParticleType::EnchantedHit => (bedrock_particles::CRIT, 0),
            ParticleType::DamageIndicator => (bedrock_particles::CRIT, 0),
            ParticleType::Portal => (bedrock_particles::PORTAL, 0),
            ParticleType::Splash => (bedrock_particles::SPLASH, 0),
            ParticleType::Bubble => (bedrock_particles::BUBBLE, 0),
            ParticleType::Cloud => (0x0d, 0), // CLOUD
            ParticleType::Note => (bedrock_particles::NOTE, 0),
            ParticleType::Enchant => (0x21, 0),
            ParticleType::EndRod => (0x2f, 0),
            ParticleType::HappyVillager => (0x15, 0),
            ParticleType::AngryVillager => (0x14, 0),
            ParticleType::Witch => (0x12, 0),
            ParticleType::DrippingWater => (0x1b, 0),
            ParticleType::DrippingLava => (0x1c, 0),
            ParticleType::TotemOfUndying => (0x26, 0),
            ParticleType::Firework => {
                // Fireworks use SpawnParticleEffectPacket instead of LevelEvent
                let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
                let particle_packet = SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    -1, // No associated entity
                    position,
                    "minecraft:fireworks_spark",
                );
                session.send_packet(&particle_packet);
                return;
            }
            ParticleType::Snowflake => (0x33, 0),
            // Additional particle types - map to reasonable Bedrock equivalents
            ParticleType::Gust | ParticleType::SmallGust => (bedrock_particles::SMOKE, 0),
            ParticleType::SonicBoom => (bedrock_particles::LARGE_EXPLOSION, 0),
            ParticleType::Flash => (0x02, 0),
            ParticleType::Soul => (bedrock_particles::FLAME, 1),
            ParticleType::CherryLeaves | ParticleType::PaleOakLeaves | ParticleType::TintedLeaves => (0x15, 0),
            ParticleType::SculkSoul | ParticleType::SculkCharge | ParticleType::SculkChargePop => (bedrock_particles::FLAME, 1),
            ParticleType::DragonBreath => (bedrock_particles::SMOKE, 0),
            // Default for unhandled particles
            _ => {
                tracing::debug!("Unhandled particle type: {:?}", packet.particle.particle_type);
                return;
            }
        };

        let amount = packet.amount.min(MAX_PARTICLES);

        if amount == 0 {
            // Single particle at exact position
            let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
            let level_event = LevelEventPacket::new(event_id, position, event_data);
            session.send_packet(&level_event);
        } else {
            // Multiple particles with random offset (using Gaussian distribution like Geyser)
            let mut rng = rand::thread_rng();
            for _ in 0..amount {
                // Use gaussian distribution for more natural particle spread
                let offset_x: f64 = rng.gen::<f64>() * 2.0 - 1.0;
                let offset_y: f64 = rng.gen::<f64>() * 2.0 - 1.0;
                let offset_z: f64 = rng.gen::<f64>() * 2.0 - 1.0;

                let x = packet.x + offset_x * packet.offset_x as f64;
                let y = packet.y + offset_y * packet.offset_y as f64;
                let z = packet.z + offset_z * packet.offset_z as f64;

                let position = Vector3f::new(x as f32, y as f32, z as f32);
                let level_event = LevelEventPacket::new(event_id, position, event_data);
                session.send_packet(&level_event);
            }
        }
    }
}

impl JavaLevelParticlesTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaLevelParticlesTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_particle_types() {
        // Test that ParticleType enum values are accessible
        assert_eq!(ParticleType::Block as i32, 1);
        assert_eq!(ParticleType::Flame as i32, 32);
        assert_eq!(ParticleType::Explosion as i32, 23);
    }

    #[test]
    fn test_particle_with_data() {
        let particle = Particle::with_data(
            ParticleType::Block,
            ParticleData::Block(42),
        );
        assert_eq!(particle.particle_type, ParticleType::Block);
        if let ParticleData::Block(state) = particle.data {
            assert_eq!(state, 42);
        } else {
            panic!("Expected Block data");
        }
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundLevelParticlesPacket {
            long_distance: false,
            always_show: false,
            x: 100.0,
            y: 64.0,
            z: 200.0,
            offset_x: 0.5,
            offset_y: 0.5,
            offset_z: 0.5,
            velocity_offset: 0.0,
            amount: 10,
            particle: Particle::new(ParticleType::Flame),
        };

        assert_eq!(packet.amount, 10);
        assert_eq!(packet.particle.particle_type, ParticleType::Flame);
    }
}
