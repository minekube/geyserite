//! Item frame entity
//!
//! Ported from: org/geysermc/geyser/entity/type/ItemFrameEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ItemFrameEntity.java
//!
//! Item frames are entities in Java but block entities in Bedrock.
//! We emulate them by placing frame blocks with block entity data.

use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::RwLock;
use uuid::Uuid;

use geyserite_protocol_java::packets::clientbound::Direction;

use crate::session::GeyserSession;

use super::base::{Entity, EntityBase, Vec3f};
use super::definitions::JavaEntityType;
use super::painting::HangingDirection;

/// Block position (integer coordinates)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Create from float position (floor)
    pub fn from_position(pos: Vec3f) -> Self {
        Self {
            x: pos.x.floor() as i32,
            y: pos.y.floor() as i32,
            z: pos.z.floor() as i32,
        }
    }
}

/// Item frame entity
///
/// Emulated as a block entity on Bedrock.
/// The frame is rendered as a minecraft:frame or minecraft:glow_frame block
/// with block entity data containing the item.
pub struct ItemFrameEntity {
    /// Base entity data
    base: EntityBase,
    /// Whether this is a glow item frame
    is_glow: bool,
    /// Block position for the frame
    bedrock_position: BlockPos,
    /// Block definition/state
    direction: RwLock<Direction>,
    /// Rotation of item in frame (0-7 * 45 degrees)
    rotation: RwLock<f32>,
    /// Cached NBT tag for block entity data
    cached_tag: RwLock<Option<valence_nbt::Compound>>,
    /// The item currently in the frame (for block picking)
    held_item: RwLock<Option<HeldItem>>,
    /// Whether entity state has changed and needs update
    changed: AtomicBool,
}

/// Simple item representation for the held item
#[derive(Debug, Clone)]
pub struct HeldItem {
    /// Item network ID
    pub id: i32,
    /// Stack count
    pub count: u8,
    /// Damage/durability
    pub damage: i16,
    /// Block entity NBT tag (if any)
    pub tag: Option<valence_nbt::Compound>,
}

impl ItemFrameEntity {
    /// Create a new item frame entity
    pub fn new(
        geyser_id: u64,
        entity_id: i32,
        uuid: Uuid,
        position: Vec3f,
        is_glow: bool,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(entity_id);
        base.set_uuid(uuid);

        let bedrock_position = BlockPos::from_position(position);

        Self {
            base,
            is_glow,
            bedrock_position,
            direction: RwLock::new(Direction::South),
            rotation: RwLock::new(0.0),
            cached_tag: RwLock::new(None),
            held_item: RwLock::new(None),
            changed: AtomicBool::new(true),
        }
    }

    /// Get the block position
    pub fn block_position(&self) -> BlockPos {
        self.bedrock_position
    }

    /// Check if this is a glow item frame
    pub fn is_glow(&self) -> bool {
        self.is_glow
    }

    /// Get the frame block identifier
    pub fn block_identifier(&self) -> &'static str {
        if self.is_glow {
            "minecraft:glow_frame"
        } else {
            "minecraft:frame"
        }
    }

    /// Get the block entity ID
    pub fn block_entity_id(&self) -> &'static str {
        if self.is_glow {
            "GlowItemFrame"
        } else {
            "ItemFrame"
        }
    }

    /// Set the direction the frame faces
    pub fn set_direction(&self, direction: Direction) {
        *self.direction.write() = direction;
        self.changed.store(true, Ordering::Release);
    }

    /// Get the current direction
    pub fn direction(&self) -> Direction {
        *self.direction.read()
    }

    /// Set item rotation (each step is 45 degrees)
    /// Java sends 0-7, we convert to degrees
    pub fn set_item_rotation(&self, rotation_step: i32) {
        let rotation = (rotation_step as f32) * 45.0;
        *self.rotation.write() = rotation;

        // Update cached tag if we have one
        if self.cached_tag.read().is_some() {
            self.rebuild_cached_tag();
        }
        self.changed.store(true, Ordering::Release);
    }

    /// Get item rotation in degrees
    pub fn item_rotation(&self) -> f32 {
        *self.rotation.read()
    }

    /// Set the item in the frame
    pub fn set_item(&self, item: Option<HeldItem>) {
        *self.held_item.write() = item.clone();

        if item.is_some() {
            self.rebuild_cached_tag();
        } else {
            *self.cached_tag.write() = Some(self.default_tag());
        }
        self.changed.store(true, Ordering::Release);
    }

    /// Get the held item
    pub fn held_item(&self) -> Option<HeldItem> {
        self.held_item.read().clone()
    }

    /// Build the default block entity tag
    fn default_tag(&self) -> valence_nbt::Compound {
        use valence_nbt::Value;

        let mut tag = valence_nbt::Compound::new();
        tag.insert("x", Value::Int(self.bedrock_position.x));
        tag.insert("y", Value::Int(self.bedrock_position.y));
        tag.insert("z", Value::Int(self.bedrock_position.z));
        tag.insert("isMovable", Value::Byte(1));
        tag.insert("id", Value::String(self.block_entity_id().to_string()));
        tag
    }

    /// Rebuild the cached tag with current item and rotation
    fn rebuild_cached_tag(&self) {
        use valence_nbt::Value;

        let mut tag = self.default_tag();
        let rotation = *self.rotation.read();
        let held_item = self.held_item.read();

        if let Some(item) = held_item.as_ref() {
            let mut item_tag = valence_nbt::Compound::new();
            item_tag.insert("Count", Value::Byte(item.count as i8));
            item_tag.insert("Damage", Value::Short(item.damage));
            item_tag.insert("Name", Value::String(format!("minecraft:item_{}", item.id)));

            if let Some(ref nbt) = item.tag {
                item_tag.insert("tag", Value::Compound(nbt.clone()));
            }

            tag.insert("Item", Value::Compound(item_tag));
            tag.insert("ItemDropChance", Value::Float(1.0));
            tag.insert("ItemRotation", Value::Float(rotation));
        }

        *self.cached_tag.write() = Some(tag);
    }

    /// Get the cached NBT tag
    pub fn cached_tag(&self) -> valence_nbt::Compound {
        self.cached_tag
            .read()
            .clone()
            .unwrap_or_else(|| self.default_tag())
    }

    /// Check if updates are pending
    pub fn has_changes(&self) -> bool {
        self.changed.load(Ordering::Acquire)
    }

    /// Clear the change flag
    pub fn clear_changes(&self) {
        self.changed.store(false, Ordering::Release);
    }

    /// Spawn the item frame (as a block)
    pub fn spawn(&self, session: &GeyserSession) {
        self.update_block(session, true);
        self.base.set_valid(true);

        tracing::debug!(
            "Spawned item frame at {:?} with java id {}",
            self.bedrock_position,
            self.base.entity_id()
        );
    }

    /// Despawn the item frame (remove the block)
    pub fn despawn(&self, session: &GeyserSession) {
        use std::collections::HashSet;
        use bedrock_protocol_rs::packet::{UpdateBlockFlag, UpdateBlockPacket};

        // Send air block to remove the frame
        let mut flags = HashSet::new();
        flags.insert(UpdateBlockFlag::Network);
        flags.insert(UpdateBlockFlag::Priority);

        let packet = UpdateBlockPacket {
            block_position_x: self.bedrock_position.x,
            block_position_y: self.bedrock_position.y,
            block_position_z: self.bedrock_position.z,
            definition_runtime_id: 0, // Air
            flags,
            data_layer: 0,
        };
        session.send_packet(&packet);

        // Remove from cache happens in the cache itself
        self.base.set_valid(false);
    }

    /// Update the block (send block update + block entity data)
    pub fn update_block(&self, session: &GeyserSession, force: bool) {
        use std::collections::HashSet;
        use bedrock_protocol_rs::packet::{
            BlockEntityDataPacket, BlockPosition, UpdateBlockFlag, UpdateBlockPacket,
        };

        if !force && !self.has_changes() {
            return;
        }

        let direction = *self.direction.read();

        // Get block runtime ID for the frame with direction
        // Uses block mappings to look up:
        // minecraft:frame[facing_direction=N, item_frame_map_bit=0, item_frame_photo_bit=0]
        let block_runtime_id = self.get_frame_block_runtime_id(session, direction);

        // Send UpdateBlockPacket
        let mut flags = HashSet::new();
        flags.insert(UpdateBlockFlag::Network);
        flags.insert(UpdateBlockFlag::Priority);
        flags.insert(UpdateBlockFlag::Neighbors);

        let update_packet = UpdateBlockPacket {
            block_position_x: self.bedrock_position.x,
            block_position_y: self.bedrock_position.y,
            block_position_z: self.bedrock_position.z,
            definition_runtime_id: block_runtime_id,
            flags,
            data_layer: 0,
        };
        session.send_packet(&update_packet);

        // Send BlockEntityDataPacket
        let tag = self.cached_tag();

        // Serialize the NBT compound to bytes
        let nbt_bytes = Self::serialize_nbt(&tag);

        let entity_packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(
                self.bedrock_position.x,
                self.bedrock_position.y as u32,
                self.bedrock_position.z,
            ),
            data: nbt_bytes,
        };
        session.send_packet(&entity_packet);

        self.clear_changes();
    }

    /// Serialize NBT compound to bytes for Bedrock
    ///
    /// Bedrock uses little-endian NBT format (network format).
    /// This manual implementation handles common types; could use nbtx::to_net_bytes()
    /// for more complex compounds if needed.
    fn serialize_nbt(compound: &valence_nbt::Compound) -> Vec<u8> {
        let mut bytes = Vec::new();

        // Write network format NBT (little-endian, no root name)

        // Tag type 10 (compound), empty name (2 bytes LE)
        bytes.push(10);
        bytes.extend_from_slice(&0u16.to_le_bytes());

        // Write each entry from the compound
        for (key, value) in compound.iter() {
            Self::write_nbt_value(&mut bytes, key, value);
        }

        // End tag
        bytes.push(0);

        bytes
    }

    /// Write a single NBT value to the buffer (little-endian)
    fn write_nbt_value(bytes: &mut Vec<u8>, name: &str, value: &valence_nbt::Value) {
        use valence_nbt::Value;

        match value {
            Value::Byte(v) => {
                bytes.push(1); // Byte tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.push(*v as u8);
            }
            Value::Short(v) => {
                bytes.push(2); // Short tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Value::Int(v) => {
                bytes.push(3); // Int tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Value::Long(v) => {
                bytes.push(4); // Long tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Value::Float(v) => {
                bytes.push(5); // Float tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Value::Double(v) => {
                bytes.push(6); // Double tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Value::String(v) => {
                bytes.push(8); // String tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&(v.len() as u16).to_le_bytes());
                bytes.extend_from_slice(v.as_bytes());
            }
            Value::Compound(compound) => {
                bytes.push(10); // Compound tag type
                bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
                bytes.extend_from_slice(name.as_bytes());
                for (key, val) in compound.iter() {
                    Self::write_nbt_value(bytes, key, val);
                }
                bytes.push(0); // End tag
            }
            // Other types can be added as needed
            _ => {
                tracing::warn!("Unsupported NBT value type for key {}: {:?}", name, value);
            }
        }
    }

    /// Get the block runtime ID for the frame
    ///
    /// Java Geyser builds an NbtMap with block state and calls:
    /// `session.getBlockMappings().getItemFrame(blockStateNbt)`
    ///
    /// The block state has: name="minecraft:frame"/"minecraft:glow_frame",
    /// states: {facing_direction=N, item_frame_map_bit=0, item_frame_photo_bit=0}
    fn get_frame_block_runtime_id(&self, session: &GeyserSession, direction: Direction) -> u32 {
        // Facing direction ordinal: 0=down, 1=up, 2=north, 3=south, 4=west, 5=east
        let facing = match direction {
            Direction::Down => 0,
            Direction::Up => 1,
            Direction::North => 2,
            Direction::South => 3,
            Direction::West => 4,
            Direction::East => 5,
        };

        // Try to look up from block mappings
        if let Some(ref mappings) = session.block_mappings() {
            if let Some(runtime_id) = mappings.get_item_frame_runtime_id(self.is_glow, facing) {
                return runtime_id;
            }
        }

        // Fallback values when block mappings not loaded - these IDs are
        // arbitrary but consistent, allowing the frame to render in some form
        if self.is_glow {
            1000 + facing // Glow frame fallback ID
        } else {
            900 + facing // Regular frame fallback ID
        }
    }

    /// Convert Java Direction to HangingDirection
    pub fn direction_to_hanging(direction: Direction) -> HangingDirection {
        match direction {
            Direction::South => HangingDirection::South,
            Direction::West => HangingDirection::West,
            Direction::North => HangingDirection::North,
            Direction::East => HangingDirection::East,
            _ => HangingDirection::South, // Up/Down default to South
        }
    }
}

impl Entity for ItemFrameEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // Item frames are block entities, not actual entities on Bedrock
        if self.is_glow {
            "minecraft:glow_frame"
        } else {
            "minecraft:frame"
        }
    }
}

impl std::fmt::Debug for ItemFrameEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemFrameEntity")
            .field("entity_id", &self.base.entity_id())
            .field("geyser_id", &self.base.geyser_id())
            .field("is_glow", &self.is_glow)
            .field("bedrock_position", &self.bedrock_position)
            .field("direction", &*self.direction.read())
            .field("rotation", &*self.rotation.read())
            .finish()
    }
}

/// Check if an entity type is an item frame
pub fn is_item_frame(entity_type: JavaEntityType) -> bool {
    matches!(
        entity_type,
        JavaEntityType::ItemFrame | JavaEntityType::GlowItemFrame
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_pos_from_position() {
        let pos = Vec3f::new(10.5, 64.2, -20.8);
        let block_pos = BlockPos::from_position(pos);
        assert_eq!(block_pos.x, 10);
        assert_eq!(block_pos.y, 64);
        assert_eq!(block_pos.z, -21);
    }

    #[test]
    fn test_item_frame_creation() {
        let entity = ItemFrameEntity::new(
            1,
            100,
            Uuid::nil(),
            Vec3f::new(10.0, 64.0, 20.0),
            false,
        );
        assert!(!entity.is_glow());
        assert_eq!(entity.block_identifier(), "minecraft:frame");
        assert_eq!(entity.block_entity_id(), "ItemFrame");
    }

    #[test]
    fn test_glow_item_frame() {
        let entity = ItemFrameEntity::new(
            1,
            100,
            Uuid::nil(),
            Vec3f::new(10.0, 64.0, 20.0),
            true,
        );
        assert!(entity.is_glow());
        assert_eq!(entity.block_identifier(), "minecraft:glow_frame");
        assert_eq!(entity.block_entity_id(), "GlowItemFrame");
    }

    #[test]
    fn test_item_rotation() {
        let entity = ItemFrameEntity::new(
            1,
            100,
            Uuid::nil(),
            Vec3f::new(10.0, 64.0, 20.0),
            false,
        );
        entity.set_item_rotation(2);
        assert_eq!(entity.item_rotation(), 90.0);
    }

    #[test]
    fn test_default_tag() {
        let entity = ItemFrameEntity::new(
            1,
            100,
            Uuid::nil(),
            Vec3f::new(10.0, 64.0, 20.0),
            false,
        );
        let tag = entity.default_tag();
        assert!(tag.contains_key("x"));
        assert!(tag.contains_key("y"));
        assert!(tag.contains_key("z"));
        assert!(tag.contains_key("id"));
    }
}
