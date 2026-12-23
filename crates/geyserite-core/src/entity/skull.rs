//! Skull player entity - displays custom player heads as entities
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SkullPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/SkullPlayerEntity.java
//!
//! Skulls with custom player skins need to be rendered as invisible player entities
//! since Bedrock doesn't support custom skull textures natively.
//!
//! Player list management for skin loading is now handled by SkinManager.sendSkinPacket()
//! instead of being managed here directly.

use uuid::Uuid;

use super::base::Vec3f;
use crate::session::GeyserSession;

// Use player_list's SerializedSkin (aliased as PlayerListSkin) which is what PlayerListEntry expects
use bedrock_protocol_rs::packet::PlayerListSkin as SerializedSkin;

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
        let needs_skin_update =
            self.textures_property != textures_property || self.skull_uuid != skull_uuid;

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

    /// Whether this entity is listed on the player list
    ///
    /// Skull entities are never listed on the player list.
    /// Added in upstream commit c8ccaf272 to handle skin packet sending correctly.
    pub fn is_listed(&self) -> bool {
        false
    }

    /// Spawn the skull entity in the world
    ///
    /// Sends:
    /// 1. PlayerListPacket (ADD) - to register the player for skin loading
    /// 2. AddPlayerPacket - to spawn the entity
    pub fn spawn_entity(&mut self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{AddPlayerPacket, PlayerListEntry, PlayerListPacket};
        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

        if self.spawned {
            return;
        }

        // Build metadata for the skull entity
        let mut metadata = EntityDataMap::default();

        // SCALE = 1.08 (slightly larger to account for block position)
        metadata.entries.insert(38, EntityDataValue::Float(1.08));
        // HEIGHT = 0.001 (tiny so it doesn't cast shadow)
        metadata.entries.insert(53, EntityDataValue::Float(0.001));
        // WIDTH = 0.001 (tiny so it doesn't block interactions)
        metadata.entries.insert(54, EntityDataValue::Float(0.001));

        // FLAGS: CAN_SHOW_NAME = false, INVISIBLE = true
        let mut flags: u64 = 0;
        // Set INVISIBLE flag (bit 5)
        flags |= 1 << 5;
        metadata
            .entries
            .insert(0, EntityDataValue::Long(flags as i64));

        // Build skin data (will be updated when actual skin is resolved)
        let skin = self.build_default_skin();

        // Create player list entry
        let entry = PlayerListEntry {
            uuid: self.entity_uuid,
            entity_id: self.entity_id as i64,
            name: String::new(), // Skull entities have no name
            xuid: String::new(),
            platform_chat_id: String::new(),
            build_platform: bedrock_protocol_rs::packet::BUILD_PLATFORM_UNKNOWN,
            skin,
            teacher: false,
            host: false,
            sub_client: false,
            color: 0,
            trusted_skin: true,
        };

        // Send PlayerListPacket to add the player (for skin loading)
        let player_list = PlayerListPacket::add(vec![entry]);
        session.send_packet(&player_list);

        // Create and send AddPlayerPacket
        let mut add_player = AddPlayerPacket::new(
            self.entity_uuid,
            String::new(), // No username for skulls
            self.entity_id,
        );
        add_player.position = (
            self.entity_position.x,
            self.entity_position.y,
            self.entity_position.z,
        );
        add_player.rotation = (0.0, self.rotation, self.rotation);
        add_player.metadata = metadata;

        session.send_packet(&add_player);

        self.spawned = true;

        tracing::trace!(
            "Spawned skull entity {} at ({}, {}, {})",
            self.entity_id,
            self.entity_position.x,
            self.entity_position.y,
            self.entity_position.z
        );
    }

    /// Despawn the skull entity from the world
    pub fn despawn_entity(&mut self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{PlayerListPacket, RemoveEntityPacket};

        if !self.spawned {
            return;
        }

        // Remove entity from the world
        let remove = RemoveEntityPacket {
            unique_entity_id: self.entity_id as i64,
        };
        session.send_packet(&remove);

        // Remove from player list
        let player_list = PlayerListPacket::remove(vec![self.entity_uuid]);
        session.send_packet(&player_list);

        self.spawned = false;

        tracing::trace!("Despawned skull entity {}", self.entity_id);
    }

    /// Update the skull entity position/rotation (without respawning)
    pub fn move_absolute(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
        use bedrock_protocol_rs::types::Vector3f;

        if !self.spawned {
            return;
        }

        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.entity_id,
            position: Vector3f::new(
                self.entity_position.x,
                self.entity_position.y,
                self.entity_position.z,
            ),
            rotation: Vector3f::new(0.0, self.rotation, self.rotation),
            on_ground: false,
            teleported: false,
            force_move: false,
            force_completion: false,
        };

        session.send_packet(&packet);
    }

    /// Update metadata to make entity visible/invisible
    pub fn update_visibility(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::SetEntityDataPacket;
        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

        if !self.spawned {
            return;
        }

        let mut metadata = EntityDataMap::default();
        let mut flags: u64 = 0;
        if !self.visible {
            // Set INVISIBLE flag (bit 5)
            flags |= 1 << 5;
        }
        metadata
            .entries
            .insert(0, EntityDataValue::Long(flags as i64));

        let packet = SetEntityDataPacket::new(self.entity_id).with_metadata(metadata);

        session.send_packet(&packet);
    }

    /// Build a default skin for the skull entity
    ///
    /// This creates minimal skin data for initial spawn. The skin will be updated
    /// asynchronously when the player head's texture is resolved from Mojang's servers.
    /// See: SkullBlockEntityTranslator.translateSkull() in Java Geyser.
    fn build_default_skin(&self) -> SerializedSkin {
        // Minimal skin data - actual texture loaded async via SkinManager
        SerializedSkin {
            skin_id: format!("skull_{}", self.entity_uuid),
            play_fab_id: String::new(),
            skin_resource_patch: r#"{"geometry":{"default":"geometry.humanoid.custom"}}"#
                .to_string(),
            skin_width: 64,
            skin_height: 64,
            // 64x64 RGBA = 16384 bytes, fill with default skin color
            skin_data: vec![0xFF; 64 * 64 * 4],
            animations: Vec::new(),
            cape_width: 0,
            cape_height: 0,
            cape_data: Vec::new(),
            geometry_data: String::new(),
            geometry_data_engine_version: String::new(),
            animation_data: String::new(),
            cape_id: String::new(),
            full_skin_id: format!("skull_{}", self.entity_uuid),
            arm_size: "wide".to_string(),
            skin_color: "#0".to_string(),
            persona_pieces: Vec::new(),
            tint_colors: Vec::new(),
            premium: false,
            persona: false,
            cape_on_classic: false,
            primary_user: false,
            override_arm_size: false,
            trusted: false,
            profile_hash: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_floor_skull_rotation() {
        assert_eq!(
            SkullPlacement::Floor { rotation: 0 }.rotation_degrees(),
            180.0
        );
        assert_eq!(
            SkullPlacement::Floor { rotation: 8 }.rotation_degrees(),
            0.0
        );
        assert_eq!(
            SkullPlacement::Floor { rotation: 4 }.rotation_degrees(),
            270.0
        );
    }

    #[test]
    fn test_wall_skull_rotation() {
        assert_eq!(
            SkullPlacement::Wall {
                direction: WallDirection::North
            }
            .rotation_degrees(),
            180.0
        );
        assert_eq!(
            SkullPlacement::Wall {
                direction: WallDirection::South
            }
            .rotation_degrees(),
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
