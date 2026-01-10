//! Evoker fangs entity
//!
//! Ported from: org/geysermc/geyser/entity/type/EvokerFangsEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/EvokerFangsEntity.java
//!
//! Represents the fangs summoned by Evokers during their attack.

use parking_lot::RwLock;
use rand::Rng;

use super::base::{Entity, EntityBase, Vec3f};
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Entity data type ID for lifetime ticks
const ENTITY_DATA_LIFETIME_TICKS: u32 = 88; // EntityDataTypes.DATA_LIFETIME_TICKS

/// Evoker fangs entity
///
/// Fangs emerge from the ground during an Evoker's attack spell.
/// They have a limited lifetime and play an attack sound when triggered.
pub struct EvokerFangsEntity {
    /// Base entity data
    base: EntityBase,

    /// Remaining lifetime in ticks
    limited_life: RwLock<i32>,

    /// Whether the attack animation has started
    attack_started: RwLock<bool>,
}

impl EvokerFangsEntity {
    /// Initial lifetime in ticks (matches Java Edition)
    const INITIAL_LIFETIME: i32 = 22;

    /// Create a new evoker fangs entity
    pub fn new(geyser_id: u64) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;

        let base = EntityBase::new(geyser_id);

        // As of 1.18.2 Bedrock, this line is required for the entity to be visible
        // 22 is the starting number on Java Edition
        base.set_entity_data(
            ENTITY_DATA_LIFETIME_TICKS,
            EntityDataValue::Int(Self::INITIAL_LIFETIME),
        );

        Self {
            base,
            limited_life: RwLock::new(Self::INITIAL_LIFETIME),
            attack_started: RwLock::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity
    }

    /// Start the attack animation
    ///
    /// Based on Java's setAttackStarted() method.
    /// Plays the chomp sound effect unless the entity is silent.
    pub fn set_attack_started(&self, session: &GeyserSession) {
        *self.attack_started.write() = true;

        if !self.base.is_silent() {
            use bedrock_protocol_rs::packet::{PlaySoundPacket};
        use bedrock_protocol_rs::types::Vector3f as BedrockVec3f;

            let pos = self.base.position();
            let mut rng = rand::thread_rng();

            // Play the chomp sound
            let packet = PlaySoundPacket {
                sound: "mob.evocation_fangs.attack".to_string(),
                position: BedrockVec3f::new(pos.x, pos.y, pos.z),
                volume: 1.0,
                pitch: rng.gen::<f32>() * 0.2 + 0.85,
            };
            session.send_packet(&packet);
        }
    }

    /// Get the current lifetime remaining
    pub fn limited_life(&self) -> i32 {
        *self.limited_life.read()
    }

    /// Check if the attack has started
    pub fn attack_started(&self) -> bool {
        *self.attack_started.read()
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Tickable for EvokerFangsEntity {
    fn tick(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::SetEntityDataPacket;
        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

        if *self.attack_started.read() {
            let mut life = self.limited_life.write();
            *life -= 1;

            if *life > 0 && *life % 2 == 0 {
                // Matches Bedrock behavior - update every 2 ticks
                let mut metadata = EntityDataMap::default();
                metadata
                    .entries
                    .insert(ENTITY_DATA_LIFETIME_TICKS, EntityDataValue::Int(*life));

                let packet = SetEntityDataPacket {
                    runtime_entity_id: self.base.geyser_id(),
                    metadata,
                    tick: 0,
                    properties: Default::default(),
                };
                session.send_packet(&packet);
            }
        }
    }
}

impl Entity for EvokerFangsEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:evocation_fang"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evoker_fangs_creation() {
        let fangs = EvokerFangsEntity::new(123);
        assert_eq!(fangs.geyser_id(), 123);
        assert_eq!(fangs.bedrock_entity_type(), "minecraft:evocation_fang");
        assert_eq!(fangs.limited_life(), 22);
        assert!(!fangs.attack_started());
    }

    #[test]
    fn test_evoker_fangs_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let fangs = EvokerFangsEntity::with_position(456, pos);
        assert_eq!(fangs.position().x, 100.0);
        assert_eq!(fangs.position().y, 64.0);
        assert_eq!(fangs.position().z, -50.0);
    }

    #[test]
    fn test_attack_started_flag() {
        let fangs = EvokerFangsEntity::new(1);
        assert!(!fangs.attack_started());

        // Simulate setting attack started
        *fangs.attack_started.write() = true;
        assert!(fangs.attack_started());
    }

    #[test]
    fn test_lifetime_can_be_modified() {
        let fangs = EvokerFangsEntity::new(1);
        assert_eq!(fangs.limited_life(), 22);

        // Simulate lifetime decrease (as tick would do)
        *fangs.limited_life.write() = 20;
        assert_eq!(fangs.limited_life(), 20);
    }

    #[test]
    fn test_entity_data_has_lifetime() {
        let fangs = EvokerFangsEntity::new(1);
        let data = fangs.build_entity_data();

        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_LIFETIME_TICKS),
            Some(EntityDataValue::Int(22))
        ));
    }
}
