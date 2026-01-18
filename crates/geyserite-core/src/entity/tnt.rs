//! TNT entity
//!
//! Ported from: org/geysermc/geyser/entity/type/TNTEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/TNTEntity.java
//!
//! Represents a primed TNT block that will explode after a fuse timer.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Entity data type ID for fuse time
const ENTITY_DATA_FUSE_TIME: u32 = 56; // EntityDataTypes.FUSE_TIME

/// Default Y offset for TNT entities
const TNT_OFFSET: f32 = 0.49;

/// TNT entity
///
/// When a TNT block is primed, it becomes this entity type and counts down
/// until it explodes.
pub struct TNTEntity {
    /// Base entity data
    base: EntityBase,

    /// Current fuse tick countdown
    current_tick: RwLock<i32>,
}

impl TNTEntity {
    /// Create a new TNT entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            current_tick: RwLock::new(0),
        }
    }

    /// Create with position (applies offset)
    ///
    /// Java TNT spawns at a position but displays offset on Bedrock.
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        // Apply the offset for correct visual positioning
        let offset_pos = Vec3f::new(position.x, position.y + TNT_OFFSET, position.z);
        entity.base.set_position(offset_pos);
        entity
    }

    /// Set the fuse length from Java metadata
    ///
    /// Based on Java's setFuseLength(IntEntityMetadata).
    /// Sets the IGNITED flag and FUSE_TIME entity data.
    pub fn set_fuse_length(&self, fuse_ticks: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        *self.current_tick.write() = fuse_ticks;
        self.base.set_flag(EntityFlag::Ignited, true);
        self.base
            .set_entity_data(ENTITY_DATA_FUSE_TIME, EntityDataValue::Int(fuse_ticks));
    }

    /// Get the current fuse tick
    pub fn current_tick(&self) -> i32 {
        *self.current_tick.read()
    }

    /// Override move absolute to apply offset
    ///
    /// Per upstream 192c7551f, uses Raw variant since TNT doesn't lerp.
    /// The moveRelative override was removed - Entity trait handles it.
    fn move_absolute_raw_impl(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool) {
        let offset_pos = Vec3f::new(position.x, position.y + TNT_OFFSET, position.z);
        self.base.move_absolute_raw(offset_pos, yaw, pitch, head_yaw, on_ground, teleported);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Tickable for TNTEntity {
    /// Tick the TNT entity to update fuse countdown
    ///
    /// Based on Java's tick() method.
    /// Updates FUSE_TIME every 5 ticks for client display.
    fn tick(&self, session: &GeyserSession) {
        let current = *self.current_tick.read();
        if current == 0 {
            // No need to update the fuse when there is none
            return;
        }

        // Update fuse time every 5 ticks
        if current % 5 == 0 {
            use bedrock_protocol_rs::packet::SetEntityDataPacket;
            use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

            let mut metadata = EntityDataMap::default();
            metadata
                .entries
                .insert(ENTITY_DATA_FUSE_TIME, EntityDataValue::Int(current));

            let packet = SetEntityDataPacket {
                runtime_entity_id: self.base.geyser_id(),
                metadata,
                tick: 0, // Tick is optional
                properties: Default::default(),
            };
            session.send_packet(&packet);
        }

        *self.current_tick.write() = current - 1;
    }
}

impl Entity for TNTEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:tnt"
    }

    /// Override to apply Y offset for TNT visual positioning
    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, _session: &GeyserSession) {
        self.move_absolute_raw_impl(position, yaw, pitch, head_yaw, on_ground, teleported);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tnt_creation() {
        let tnt = TNTEntity::new(123);
        assert_eq!(tnt.geyser_id(), 123);
        assert_eq!(tnt.bedrock_entity_type(), "minecraft:tnt");
        assert_eq!(tnt.current_tick(), 0);
    }

    #[test]
    fn test_tnt_with_position_applies_offset() {
        let pos = Vec3f::new(10.0, 64.0, -20.5);
        let tnt = TNTEntity::with_position(456, pos);

        // Y should have the offset applied
        assert_eq!(tnt.position().x, 10.0);
        assert!((tnt.position().y - 64.49).abs() < 0.01);
        assert_eq!(tnt.position().z, -20.5);
    }

    #[test]
    fn test_set_fuse_length() {
        let tnt = TNTEntity::new(1);
        tnt.set_fuse_length(80);

        assert_eq!(tnt.current_tick(), 80);
        assert!(tnt.base.get_flag(EntityFlag::Ignited));
    }

    #[test]
    fn test_move_absolute_raw_applies_offset() {
        let tnt = TNTEntity::with_position(1, Vec3f::new(0.0, 64.0, 0.0));
        tnt.move_absolute_raw_impl(Vec3f::new(1.0, 65.0, 1.0), 0.0, 0.0, 0.0, false, false);

        assert_eq!(tnt.position().x, 1.0);
        // Should have the offset applied
        assert!((tnt.position().y - 65.49).abs() < 0.01);
        assert_eq!(tnt.position().z, 1.0);
    }

    #[test]
    fn test_entity_data_contains_fuse_time() {
        let tnt = TNTEntity::new(1);
        tnt.set_fuse_length(80);
        let data = tnt.build_entity_data();

        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_FUSE_TIME),
            Some(EntityDataValue::Int(80))
        ));
    }
}
