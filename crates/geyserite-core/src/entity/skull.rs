//! Skull player entity - displays custom player heads as entities
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SkullPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/SkullPlayerEntity.java
//!
//! Skulls with custom player skins need to be rendered as invisible player entities
//! since Bedrock doesn't support custom skull textures natively.

use uuid::Uuid;

use super::base::Vec3f;

/// Wall skull direction for positioning
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallDirection {
    North,
    South,
    East,
    West,
}

impl WallDirection {
    /// Get the rotation degrees for this wall direction
    pub fn rotation_degrees(&self) -> f32 {
        match self {
            WallDirection::North => 180.0,
            WallDirection::South => 0.0,
            WallDirection::West => 90.0,
            WallDirection::East => 270.0,
        }
    }

    /// Get the position offset for this wall direction
    pub fn position_offset(&self) -> (f32, f32) {
        match self {
            WallDirection::North => (0.0, 0.24),
            WallDirection::South => (0.0, -0.24),
            WallDirection::West => (0.24, 0.0),
            WallDirection::East => (-0.24, 0.0),
        }
    }
}

/// Skull placement type
#[derive(Debug, Clone, Copy)]
pub enum SkullPlacement {
    /// Floor skull with rotation (0-15, each = 22.5 degrees)
    Floor { rotation: u8 },
    /// Wall skull facing a direction
    Wall { direction: WallDirection },
}

impl SkullPlacement {
    /// Get the entity rotation for this placement
    pub fn rotation_degrees(&self) -> f32 {
        match self {
            SkullPlacement::Floor { rotation } => (180.0 + (*rotation as f32) * 22.5) % 360.0,
            SkullPlacement::Wall { direction } => direction.rotation_degrees(),
        }
    }
}

/// A skull player entity that renders custom player heads
#[derive(Debug)]
pub struct SkullPlayerEntity {
    /// Entity ID for this skull entity
    pub entity_id: u64,
    /// UUID of this entity (randomly generated)
    pub entity_uuid: Uuid,
    /// UUID of the skull owner
    pub skull_uuid: Option<Uuid>,
    /// Block position of the skull
    pub position: (i32, i32, i32),
    /// Current entity position (with offsets applied)
    pub entity_position: Vec3f,
    /// Entity rotation
    pub rotation: f32,
    /// Textures property (base64 encoded)
    pub textures_property: Option<String>,
    /// Whether the entity is currently spawned
    pub spawned: bool,
    /// Whether the entity is visible (waiting for skin load)
    pub visible: bool,
}

impl SkullPlayerEntity {
    /// Create a new skull entity
    pub fn new(entity_id: u64, position: (i32, i32, i32)) -> Self {
        Self {
            entity_id,
            entity_uuid: Uuid::new_v4(),
            skull_uuid: None,
            position,
            entity_position: Vec3f::zero(),
            rotation: 0.0,
            textures_property: None,
            spawned: false,
            visible: false,
        }
    }

    /// Update the skull entity with new skull data
    pub fn update_skull(
        &mut self,
        skull_uuid: Option<Uuid>,
        textures_property: Option<String>,
        placement: SkullPlacement,
    ) {
        let needs_skin_update = self.textures_property != textures_property
            || self.skull_uuid != skull_uuid;

        self.skull_uuid = skull_uuid;
        self.textures_property = textures_property;

        // Calculate entity position
        let (bx, by, bz) = self.position;
        let mut x = bx as f32 + 0.5;
        let mut y = by as f32 - 0.01;
        let mut z = bz as f32 + 0.5;

        match placement {
            SkullPlacement::Floor { .. } => {
                // Floor skulls are centered on the block
            }
            SkullPlacement::Wall { direction } => {
                // Wall skulls are offset towards the wall
                y += 0.25;
                let (dx, dz) = direction.position_offset();
                x += dx;
                z += dz;
            }
        }

        self.entity_position = Vec3f::new(x, y, z);
        self.rotation = placement.rotation_degrees();

        if needs_skin_update {
            // Hide entity while loading new skin
            self.visible = false;
        }
    }

    /// Get the metadata to send to Bedrock
    ///
    /// Returns the entity data types that should be set:
    /// - SCALE: 1.08 (slightly larger to account for block position)
    /// - HEIGHT: 0.001 (tiny so it doesn't cast shadow)
    /// - WIDTH: 0.001 (tiny so it doesn't block interactions)
    /// - CAN_SHOW_NAME: false
    /// - INVISIBLE: !self.visible
    pub fn get_metadata_scale(&self) -> f32 {
        1.08
    }

    pub fn get_metadata_height(&self) -> f32 {
        0.001
    }

    pub fn get_metadata_width(&self) -> f32 {
        0.001
    }

    /// Mark the skin as loaded and make entity visible
    pub fn on_skin_loaded(&mut self) {
        self.visible = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_floor_skull_rotation() {
        assert_eq!(SkullPlacement::Floor { rotation: 0 }.rotation_degrees(), 180.0);
        assert_eq!(SkullPlacement::Floor { rotation: 8 }.rotation_degrees(), 0.0);
        assert_eq!(SkullPlacement::Floor { rotation: 4 }.rotation_degrees(), 270.0);
    }

    #[test]
    fn test_wall_skull_rotation() {
        assert_eq!(
            SkullPlacement::Wall { direction: WallDirection::North }.rotation_degrees(),
            180.0
        );
        assert_eq!(
            SkullPlacement::Wall { direction: WallDirection::South }.rotation_degrees(),
            0.0
        );
    }

    #[test]
    fn test_skull_entity_creation() {
        let entity = SkullPlayerEntity::new(12345, (10, 64, 20));
        assert_eq!(entity.entity_id, 12345);
        assert_eq!(entity.position, (10, 64, 20));
        assert!(!entity.spawned);
        assert!(!entity.visible);
    }

    #[test]
    fn test_skull_entity_update() {
        let mut entity = SkullPlayerEntity::new(12345, (10, 64, 20));
        entity.update_skull(
            Some(Uuid::nil()),
            Some("textures".to_string()),
            SkullPlacement::Floor { rotation: 8 },
        );

        assert_eq!(entity.rotation, 0.0); // rotation 8 = 180 + 8*22.5 = 360 % 360 = 0
        assert_eq!(entity.entity_position.x, 10.5);
        assert!(!entity.visible); // Not visible until skin loads
    }
}
