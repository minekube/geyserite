//! Java explode translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java
//!
//! This translator handles explosion effects (TNT, creepers, etc).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java explode packet
#[derive(Debug, Clone)]
pub struct ClientboundExplodePacket {
    /// Explosion center X
    pub x: f64,
    /// Explosion center Y
    pub y: f64,
    /// Explosion center Z
    pub z: f64,
    /// Explosion power/radius
    pub power: f32,
    /// Player knockback X (if affected)
    pub knockback_x: Option<f32>,
    /// Player knockback Y (if affected)
    pub knockback_y: Option<f32>,
    /// Player knockback Z (if affected)
    pub knockback_z: Option<f32>,
    /// Block positions destroyed (optional, for particle effects)
    pub destroyed_blocks: Vec<(i32, i32, i32)>,
}

/// Translator for Java explode packets
pub struct JavaExplodeTranslator;

impl PacketTranslator<ClientboundExplodePacket> for JavaExplodeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundExplodePacket) {
        use bedrockrs_proto::v786::enums::LevelEvent;
        use bedrockrs_proto::v786::packets::{LevelEventGenericPacket, SetActorMotionPacket};
        use bedrockrs_proto::v786::types::ActorRuntimeID;
        use bedrockrs_proto::v786::GamePackets;

        // Build NBT data for the explosion event
        let nbt = nbtx::Value::Compound(
            [
                ("originX".to_string(), nbtx::Value::Float(packet.x as f32)),
                ("originY".to_string(), nbtx::Value::Float(packet.y as f32)),
                ("originZ".to_string(), nbtx::Value::Float(packet.z as f32)),
            ]
            .into_iter()
            .collect(),
        );

        // Send block explosion particle effect
        let level_event = LevelEventGenericPacket {
            event_id: LevelEvent::ParticlesBlockExplosion,
            event_data: nbt,
        };
        session.queue_upstream_packet(GamePackets::LevelEventGeneric(level_event));

        // Play explosion sound
        // Random pitch between 0.56 and 0.84 (Java formula: (1.0 + (rand - rand) * 0.2) * 0.7)
        let mut rng = rand::thread_rng();
        let rand1: f32 = rand::Rng::gen(&mut rng);
        let rand2: f32 = rand::Rng::gen(&mut rng);
        let pitch = (1.0 + (rand1 - rand2) * 0.2) * 0.7;

        // TODO: Use proper sound system
        // For now, we'll use a LevelEvent for the explosion sound
        use bedrockrs_proto::v786::packets::LevelEventPacket;
        let sound_event = LevelEventPacket {
            event_id: 2008, // Explosion particle/sound
            position: vek::Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32),
            data: 0,
        };
        session.queue_upstream_packet(GamePackets::LevelEvent(sound_event));

        // Apply knockback to player if present
        if let (Some(kx), Some(ky), Some(kz)) = (packet.knockback_x, packet.knockback_y, packet.knockback_z) {
            use crate::entity::Entity;
            use crate::entity::Vec3f;

            // Get current player motion and add knockback
            let player_entity = session.player_entity();
            let current_motion = player_entity.motion();
            let new_motion = Vec3f::new(
                current_motion.x + kx,
                current_motion.y + ky,
                current_motion.z + kz,
            );

            // Update player entity motion
            player_entity.set_motion(new_motion);

            // Send motion packet to client
            let motion_packet = SetActorMotionPacket {
                target_runtime_id: ActorRuntimeID(player_entity.geyser_id()),
                motion: vek::Vec3::new(new_motion.x, new_motion.y, new_motion.z),
                server_tick: 0,
            };
            session.queue_upstream_packet(GamePackets::SetActorMotion(motion_packet));

            tracing::trace!(
                "Applied explosion knockback: ({}, {}, {})",
                kx,
                ky,
                kz
            );
        }

        tracing::trace!(
            "Explosion at ({}, {}, {}) power {} destroyed {} blocks",
            packet.x,
            packet.y,
            packet.z,
            packet.power,
            packet.destroyed_blocks.len()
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
            x: 100.0,
            y: 64.0,
            z: 200.0,
            power: 4.0,
            knockback_x: Some(0.5),
            knockback_y: Some(0.3),
            knockback_z: Some(-0.2),
            destroyed_blocks: vec![(100, 64, 200), (101, 64, 200)],
        };

        assert_eq!(packet.power, 4.0);
        assert_eq!(packet.destroyed_blocks.len(), 2);
    }

    #[test]
    fn test_no_knockback() {
        let packet = ClientboundExplodePacket {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            power: 2.0,
            knockback_x: None,
            knockback_y: None,
            knockback_z: None,
            destroyed_blocks: vec![],
        };

        assert!(packet.knockback_x.is_none());
    }
}
