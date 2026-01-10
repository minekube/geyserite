//! Lightning entity
//!
//! Ported from: org/geysermc/geyser/entity/type/LightningEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/LightningEntity.java
//!
//! Represents a lightning bolt strike in the world.

use rand::Rng;

use super::base::{Entity, EntityBase, Vec3f};
use crate::session::GeyserSession;

/// Lightning entity
///
/// Lightning bolts are spawned during thunderstorms or when summoned.
/// On spawn, we play thunder and impact sound effects since Java Edition
/// handles these client-side.
pub struct LightningEntity {
    /// Base entity data
    base: EntityBase,
}

impl LightningEntity {
    /// Create a new lightning entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity
    }

    /// Spawn the lightning entity with sound effects
    ///
    /// Based on Java's spawnEntity() method.
    /// Plays thunder and lightning impact sounds, which are done
    /// client-side on Java Edition as of 1.17.1.
    pub fn spawn_with_sounds(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{PlaySoundPacket};
        use bedrock_protocol_rs::types::Vector3f as BedrockVec3f;

        let pos = self.base.position();
        let position = BedrockVec3f::new(pos.x, pos.y, pos.z);

        let mut rng = rand::thread_rng();

        // Thunder sound
        let thunder_packet = PlaySoundPacket {
            sound: "ambient.weather.thunder".to_string(),
            position,
            pitch: 0.8 + rng.gen::<f32>() * 0.2,
            volume: 10000.0, // Really - this is how loud thunder is
        };
        session.send_packet(&thunder_packet);

        // Lightning impact sound
        let impact_packet = PlaySoundPacket {
            sound: "ambient.weather.lightning.impact".to_string(),
            position,
            pitch: 0.5 + rng.gen::<f32>() * 0.2,
            volume: 2.0,
        };
        session.send_packet(&impact_packet);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for LightningEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:lightning_bolt"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lightning_creation() {
        let lightning = LightningEntity::new(123);
        assert_eq!(lightning.geyser_id(), 123);
        assert_eq!(lightning.bedrock_entity_type(), "minecraft:lightning_bolt");
    }

    #[test]
    fn test_lightning_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let lightning = LightningEntity::with_position(456, pos);
        assert_eq!(lightning.position().x, 100.0);
        assert_eq!(lightning.position().y, 64.0);
        assert_eq!(lightning.position().z, -50.0);
    }
}
