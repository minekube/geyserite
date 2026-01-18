//! Shulker entity - box-like hostile mob found in End cities
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ShulkerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ShulkerEntity.java
//!
//! Shulkers are box-like mobs that hide in blocks and shoot homing projectiles.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::golem::GolemEntity;
use super::mob::Leashable;
use crate::session::GeyserSession;

/// Entity data type ID for variant (color)
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for shulker attach face
const ENTITY_DATA_SHULKER_ATTACH_FACE: u32 = 77; // EntityDataTypes.SHULKER_ATTACH_FACE

/// Entity data type ID for shulker peek amount
const ENTITY_DATA_SHULKER_PEEK_AMOUNT: u32 = 78; // EntityDataTypes.SHULKER_PEEK_AMOUNT

/// Direction enum for attach face
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Direction {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Down,
        }
    }
}

/// Shulker entity
///
/// Shulkers are hostile mobs that look like blocks and teleport.
pub struct ShulkerEntity {
    /// The golem entity this shulker wraps
    golem: GolemEntity,
}

impl ShulkerEntity {
    /// Create a new shulker entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            golem: GolemEntity::new(geyser_id, "minecraft:shulker"),
        };
        entity.init_shulker();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            golem: GolemEntity::with_position(geyser_id, "minecraft:shulker", position),
        };
        entity.init_shulker();
        entity
    }

    /// Initialize shulker metadata
    fn init_shulker(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Indicate that invisibility should be fixed through the resource pack
        self.golem.creature().base().set_flag(EntityFlag::Bribed, true);

        // As of 1.19.4, it seems Java no longer sends the shulker color if it's the default color on initial spawn
        // We still need the special case for 16 color in set_shulker_color though as it will send it for an entity metadata update
        self.golem.creature().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(16),
        );

        // Enable collision
        self.golem.creature().base().set_flag(EntityFlag::Collidable, true);

        // This is vanilla behaviour (BDS does this), without this as of 1.21.93 entity became fully invisible.
        // Doing this allows the invisible parity support inside GeyserOptionalPack to work again.
        self.golem.creature().base().set_flag(EntityFlag::RenderWhenInvisible, true);
    }

    /// Set attached face direction
    ///
    /// Based on Java's setAttachedFace(EntityMetadata<Direction, ?>).
    pub fn set_attached_face(&self, direction: Direction) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.golem.creature().base().set_entity_data(
            ENTITY_DATA_SHULKER_ATTACH_FACE,
            EntityDataValue::Byte(direction as i8),
        );
    }

    /// Set shulker height (peek amount)
    ///
    /// Based on Java's setShulkerHeight(ByteEntityMetadata).
    pub fn set_shulker_height(&self, height: i8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.golem.creature().base().set_entity_data(
            ENTITY_DATA_SHULKER_PEEK_AMOUNT,
            EntityDataValue::Byte(height),
        );
    }

    /// Set shulker color
    ///
    /// Based on Java's setShulkerColor(ByteEntityMetadata).
    /// The color mapping is different between Java and Bedrock.
    pub fn set_shulker_color(&self, color: i8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let bedrock_variant = if color == 16 {
            // 16 is default on both editions
            16
        } else {
            // Every other shulker color is offset 15 in bedrock edition
            (color - 15).abs() as i32
        };

        self.golem.creature().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(bedrock_variant),
        );
    }

    /// Check if this is an enemy (always true for shulker)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.golem.creature().base().build_entity_data()
    }
}

impl Leashable for ShulkerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.golem.creature().mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.golem.creature().mob().leash_holder_bedrock_id()
    }
}

impl Entity for ShulkerEntity {
    fn base(&self) -> &EntityBase {
        self.golem.creature().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:shulker"
    }

    /// Override to bypass lerping for Shulkers
    ///
    /// Per upstream 192c7551f, shulkers don't lerp their position.
    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, _session: &GeyserSession) {
        self.base().move_absolute_raw(position, yaw, pitch, head_yaw, on_ground, teleported);
    }

    /// Override to bypass lerping for Shulkers
    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, _session: &GeyserSession) {
        self.base().move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_shulker_creation() {
        let shulker = ShulkerEntity::new(123);
        assert_eq!(shulker.geyser_id(), 123);
        assert_eq!(shulker.bedrock_entity_type(), "minecraft:shulker");
        assert!(shulker.is_enemy());

        // Check initial flags
        assert!(shulker.golem.creature().base().get_flag(EntityFlag::Bribed));
        assert!(shulker.golem.creature().base().get_flag(EntityFlag::Collidable));
        assert!(shulker.golem.creature().base().get_flag(EntityFlag::RenderWhenInvisible));
    }

    #[test]
    fn test_shulker_color() {
        let shulker = ShulkerEntity::new(1);

        // Default color (16)
        let data = shulker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(16))
        ));

        // Set color 0 (should become 15 in bedrock)
        shulker.set_shulker_color(0);
        let data = shulker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(15))
        ));

        // Set color 5 (should become 10 in bedrock)
        shulker.set_shulker_color(5);
        let data = shulker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(10))
        ));
    }

    #[test]
    fn test_shulker_peek() {
        let shulker = ShulkerEntity::new(1);
        shulker.set_shulker_height(50);

        let data = shulker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_SHULKER_PEEK_AMOUNT),
            Some(EntityDataValue::Byte(50))
        ));
    }

    #[test]
    fn test_shulker_attach_face() {
        let shulker = ShulkerEntity::new(1);
        shulker.set_attached_face(Direction::Up);

        let data = shulker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_SHULKER_ATTACH_FACE),
            Some(EntityDataValue::Byte(1))
        ));
    }

    #[test]
    fn test_shulker_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let shulker = ShulkerEntity::with_position(333, pos);
        assert_eq!(shulker.position().x, 100.0);
        assert_eq!(shulker.position().y, 64.0);
        assert_eq!(shulker.position().z, -50.0);
    }
}
