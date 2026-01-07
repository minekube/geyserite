//! Java level particles translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//!
//! This translator handles spawning particles in the world.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use rand::Rng;

/// Maximum particles to spawn per packet (to prevent lag)
const MAX_PARTICLES: i32 = 100;

/// Particle type
#[derive(Debug, Clone)]
pub enum ParticleType {
    /// Block crack particles
    Block { block_state: i32 },
    /// Falling dust particles
    FallingDust { block_state: i32 },
    /// Item crack particles
    Item { item_id: i32, damage: i32 },
    /// Dust particles (redstone dust, etc)
    Dust { color: i32 },
    /// Dust color transition
    DustColorTransition { from_color: i32, to_color: i32 },
    /// Explosion particles
    Explosion,
    /// Explosion emitter
    ExplosionEmitter,
    /// Smoke particles
    Smoke,
    /// Large smoke
    LargeSmoke,
    /// Flame particles
    Flame,
    /// Soul fire flame
    SoulFireFlame,
    /// Heart particles
    Heart,
    /// Crit particles
    Crit,
    /// Enchanted hit
    EnchantedHit,
    /// Damage indicator
    DamageIndicator,
    /// Portal particles
    Portal,
    /// Splash particles
    Splash,
    /// Bubble particles
    Bubble,
    /// Cloud particles
    Cloud,
    /// Note particles
    Note,
    /// Enchant particles
    Enchant,
    /// End rod particles
    EndRod,
    /// Happy villager
    HappyVillager,
    /// Angry villager
    AngryVillager,
    /// Witch particles
    Witch,
    /// Dripping water
    DrippingWater,
    /// Dripping lava
    DrippingLava,
    /// Totem of undying
    Totem,
    /// Firework particles
    Firework,
    /// Snowflake
    Snowflake,
    /// Unknown/generic particle
    Unknown { name: String },
}

/// Java level particles packet
#[derive(Debug, Clone)]
pub struct ClientboundLevelParticlesPacket {
    /// Particle type
    pub particle: ParticleType,
    /// Position X
    pub x: f64,
    /// Position Y
    pub y: f64,
    /// Position Z
    pub z: f64,
    /// Offset X (random spread)
    pub offset_x: f32,
    /// Offset Y (random spread)
    pub offset_y: f32,
    /// Offset Z (random spread)
    pub offset_z: f32,
    /// Particle speed/data
    pub max_speed: f32,
    /// Number of particles to spawn
    pub amount: i32,
    /// Whether to show particles regardless of distance
    pub always_show: bool,
}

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
        use bedrock_protocol_rs::packet::{LevelEventPacket, SpawnParticleEffectPacket, Vector3f};

        let (event_id, event_data) = match &packet.particle {
            ParticleType::Block { block_state } => {
                // Map Java block state to Bedrock block runtime ID
                use crate::registry::BlockRegistries;
                let bedrock_id = BlockRegistries::get_default_mappings()
                    .map(|m| m.get_bedrock_block_id(*block_state))
                    .unwrap_or(*block_state);
                (bedrock_particles::CRACK_BLOCK, bedrock_id)
            }
            ParticleType::FallingDust { block_state } => {
                // Map Java block state to Bedrock block runtime ID
                use crate::registry::BlockRegistries;
                let bedrock_id = BlockRegistries::get_default_mappings()
                    .map(|m| m.get_bedrock_block_id(*block_state))
                    .unwrap_or(*block_state);
                (bedrock_particles::FALLING_DUST, bedrock_id)
            }
            ParticleType::Item { item_id, damage } => {
                // Pack item ID and damage into data
                let data = (*item_id << 16) | (*damage & 0xFFFF);
                (0x08, data) // ICON_CRACK
            }
            ParticleType::Dust { color } => {
                (bedrock_particles::FALLING_DUST, *color)
            }
            ParticleType::DustColorTransition { from_color, to_color: _ } => {
                // TODO: Proper color transition
                (bedrock_particles::FALLING_DUST, *from_color)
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
            ParticleType::Totem => (0x26, 0),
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
            ParticleType::Unknown { name } => {
                tracing::debug!("Unknown particle type: {}", name);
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
            // Multiple particles with random offset
            let mut rng = rand::thread_rng();
            for _ in 0..amount {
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
        let block_particle = ParticleType::Block { block_state: 1 };
        if let ParticleType::Block { block_state } = block_particle {
            assert_eq!(block_state, 1);
        }
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundLevelParticlesPacket {
            particle: ParticleType::Flame,
            x: 100.0,
            y: 64.0,
            z: 200.0,
            offset_x: 0.5,
            offset_y: 0.5,
            offset_z: 0.5,
            max_speed: 0.0,
            amount: 10,
            always_show: false,
        };

        assert_eq!(packet.amount, 10);
    }
}
