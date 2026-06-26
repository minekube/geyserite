//! Item entity type (dropped items)
//!
//! Ported from: org/geysermc/geyser/entity/type/ItemEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ItemEntity.java
//!
//! Handles dropped item entities in the world. Items use AddItemEntityPacket
//! for spawning and need special handling for physics simulation.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::throwable::Tickable;
use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::ItemData;

/// Dropped item entity
///
/// Items are spawned with AddItemEntityPacket and can be updated
/// when metadata arrives with the item stack information.
pub struct ItemEntity {
    /// Base entity data
    base: EntityBase,

    /// The item being dropped (initially empty, set from metadata)
    item: RwLock<Option<ItemData>>,

    /// Water level at entity position (-1 = not in water, 0+ = water level)
    water_level: RwLock<i32>,

    /// Last known Java server position
    last_java_position: RwLock<Vec3f>,
}

impl ItemEntity {
    /// Entity offset for visual positioning
    pub const OFFSET: f32 = 0.125;

    /// Create a new item entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            item: RwLock::new(None),
            water_level: RwLock::new(-1),
            last_java_position: RwLock::new(Vec3f::zero()),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        *entity.last_java_position.write() = position;
        entity
    }

    /// Get the current item data
    pub fn item(&self) -> Option<ItemData> {
        self.item.read().clone()
    }

    /// Set the item data
    ///
    /// This is called when entity metadata arrives with the item stack.
    /// If item data already exists and is different, the entity is respawned.
    pub fn set_item(&self, session: &GeyserSession, item: ItemData) {
        let current = self.item.read().clone();

        if current.is_none() {
            // First time setting item - spawn the entity
            *self.item.write() = Some(item);
            self.spawn_entity(session);
        } else if let Some(current_item) = current {
            // Check if items are equal (ignoring count for visual purposes)
            if items_visually_equal(&current_item, &item) {
                if current_item.count != item.count {
                    // Just count updated - send stack size update
                    use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

                    *self.item.write() = Some(item.clone());
                    let packet = EntityEventPacket {
                        runtime_entity_id: self.base.geyser_id(),
                        event_type: EntityEventType::UpdateItemStackSize,
                        data: item.count as i32,
                    };
                    session.send_packet(&packet);
                }
                // Otherwise items are identical, no update needed
            } else {
                // Item type changed - respawn entity
                *self.item.write() = Some(item);
                self.despawn_entity(session);
                self.spawn_entity(session);
            }
        }
    }

    /// Spawn the item entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::AddItemEntityPacket;

        let item = match self.item.read().clone() {
            Some(i) => i,
            None => return, // Can't spawn without item data
        };

        self.base.set_valid(true);

        let pos = self.base.position();
        let motion = self.base.motion();

        let packet = AddItemEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
            runtime_entity_id: self.base.geyser_id(),
            item_in_hand: item,
            position: (pos.x, pos.y + Self::OFFSET, pos.z),
            motion: (motion.x, motion.y, motion.z),
            metadata: self.base.build_entity_data(),
            from_fishing: false,
        };

        session.send_packet(&packet);
        tracing::trace!(
            "Spawned item entity {} at ({}, {}, {})",
            self.base.geyser_id(),
            pos.x,
            pos.y,
            pos.z
        );
    }

    /// Despawn the item entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&packet);
        self.base.set_valid(false);
    }

    /// Check if this entity should be removed due to falling into the void
    ///
    /// Removes the entity if it's 64 blocks below the world minimum Y.
    /// If the entity is in the void, it's removed from the entity cache and despawned.
    pub fn removed_in_void(&self, session: &GeyserSession) -> bool {
        let min_y = session.dimension_min_y();
        if self.base.position().y < (min_y as f32 - 64.0) {
            // Remove from entity cache and despawn
            let geyser_id = self.base.geyser_id();
            session
                .entity_cache()
                .write()
                .remove_entity_by_geyser_id(geyser_id);
            self.despawn_entity(session);

            tracing::trace!("Item entity {} removed in void", geyser_id);
            true
        } else {
            false
        }
    }

    /// Check if the entity is in water
    pub fn is_in_water(&self) -> bool {
        *self.water_level.read() != -1
    }

    /// Get the gravity for this entity
    pub fn get_gravity(&self) -> f32 {
        if self.base.get_flag(EntityFlag::HasGravity)
            && !self.base.is_on_ground()
            && !self.is_in_water()
        {
            // Gravity can change if the item is in water/lava, but
            // the server calculates the motion & position for us
            0.04
        } else {
            0.0
        }
    }

    /// Get the drag/slipperiness factor
    ///
    /// When on ground, uses block slipperiness. Otherwise 0.98.
    /// Ported from: org/geysermc/geyser/entity/type/ItemEntity.java
    pub fn get_drag(&self, session: &GeyserSession) -> f32 {
        use crate::level::block::get_slipperiness;

        if self.base.is_on_ground() {
            // Get the block beneath the entity
            let pos = self.base.position();
            let block_x = pos.x.floor() as i32;
            let block_y = (pos.y - 0.5).floor() as i32; // Block beneath
            let block_z = pos.z.floor() as i32;

            // Get block state from chunk cache
            let block_state = session
                .chunk_cache()
                .read()
                .get_block_at(block_x, block_y, block_z);

            // Get slipperiness and multiply by 0.98
            get_slipperiness(block_state) * 0.98
        } else {
            0.98
        }
    }

    /// Move the entity to an absolute position with immediate update
    pub fn move_absolute_immediate(
        &self,
        session: &GeyserSession,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
    ) {
        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        // Calculate offset based on water level
        let water_level = *self.water_level.read();
        let offset = if water_level == 0 {
            // Item is in a full block of water - move down
            -Self::OFFSET
        } else {
            Self::OFFSET
        };

        // Adjust position with offset
        let adjusted_pos = Vec3f::new(position.x, position.y + offset, position.z);

        let mut packet = MoveEntityDeltaPacket::new(self.base.geyser_id());

        if on_ground {
            packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }
        self.base.set_on_ground(on_ground);

        if teleported {
            packet.set_flag(MoveEntityDeltaFlag::Teleporting, true);
        }

        // Set position (items don't rotate, so always use 0 for rotation)
        let current_pos = self.base.position();

        if current_pos.x != adjusted_pos.x {
            packet.set_flag(MoveEntityDeltaFlag::HasX, true);
            packet.x = adjusted_pos.x;
        }
        if current_pos.y + offset != adjusted_pos.y {
            packet.set_flag(MoveEntityDeltaFlag::HasY, true);
            packet.y = adjusted_pos.y;
        }
        if current_pos.z != adjusted_pos.z {
            packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
            packet.z = adjusted_pos.z;
        }

        // Store the original position (without offset)
        self.base.set_position(position);

        // Only send if there are changes
        if packet.flags != 0 {
            session.send_packet(&packet);
        }

        // Update water level for next movement calculation
        self.update_water_level(session);
        let _ = (yaw, pitch, head_yaw); // Unused for items
    }

    /// Update the water level at the entity's current position
    ///
    /// This is called after each movement to determine if the item is in water
    /// for the next tick's physics calculations.
    fn update_water_level(&self, session: &GeyserSession) {
        use crate::level::block::get_water_level;

        let pos = self.base.position();
        let block_x = pos.x.floor() as i32;
        let block_y = pos.y.floor() as i32;
        let block_z = pos.z.floor() as i32;

        let block_state = session
            .chunk_cache()
            .read()
            .get_block_at(block_x, block_y, block_z);

        *self.water_level.write() = get_water_level(block_state);
    }

    /// Move relative to last Java position
    pub fn move_relative(
        &self,
        session: &GeyserSession,
        rel_x: f64,
        rel_y: f64,
        rel_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
    ) {
        let last_pos = *self.last_java_position.read();
        let new_pos = Vec3f::new(
            last_pos.x + rel_x as f32,
            last_pos.y + rel_y as f32,
            last_pos.z + rel_z as f32,
        );
        self.move_absolute_immediate(session, new_pos, yaw, pitch, head_yaw, on_ground, false);
        *self.last_java_position.write() = self.base.position();
    }

    /// Move to absolute position
    pub fn move_absolute(
        &self,
        session: &GeyserSession,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
    ) {
        self.move_absolute_immediate(
            session, position, yaw, pitch, head_yaw, on_ground, teleported,
        );
        *self.last_java_position.write() = self.base.position();
    }
}

impl Tickable for ItemEntity {
    fn tick(&self, session: &GeyserSession) {
        if self.removed_in_void(session) || self.base.vehicle().is_some() || self.is_in_water() {
            return;
        }

        let motion = self.base.motion();
        let position = self.base.position();

        // Skip physics if on ground and not moving horizontally
        let horizontal_speed_sq = motion.x * motion.x + motion.z * motion.z;
        if self.base.is_on_ground() && horizontal_speed_sq <= 0.00001 {
            return;
        }

        // Apply motion
        let new_pos = position.add(motion);

        self.move_absolute_immediate(
            session,
            new_pos,
            0.0,
            0.0,
            0.0,
            self.base.is_on_ground(),
            false,
        );

        // Apply physics
        let gravity = self.get_gravity();
        let drag = self.get_drag(session);

        // motion = (motion.x * drag, motion.y * 0.98 - gravity, motion.z * drag)
        let new_motion = Vec3f::new(motion.x * drag, motion.y * 0.98 - gravity, motion.z * drag);
        self.base.set_motion(new_motion);
    }
}

impl Entity for ItemEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:item"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn tick(&self, session: &crate::session::GeyserSession) {
        // Delegate to Tickable implementation
        Tickable::tick(self, session);
    }
}

/// Check if two items are visually equal (ignoring count)
///
/// Compares runtime_id, damage, and NBT data.
fn items_visually_equal(a: &ItemData, b: &ItemData) -> bool {
    a.runtime_id == b.runtime_id
        && a.damage == b.damage
        && a.nbt_data == b.nbt_data
        && a.can_place == b.can_place
        && a.can_break == b.can_break
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_entity_creation() {
        let entity = ItemEntity::new(123);
        assert_eq!(entity.geyser_id(), 123);
        assert!(entity.item().is_none());
        assert!(!entity.is_in_water());
    }

    #[test]
    fn test_item_entity_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let entity = ItemEntity::with_position(456, pos);
        assert_eq!(entity.position().x, 10.0);
        assert_eq!(entity.position().y, 64.0);
        assert_eq!(entity.position().z, -20.0);
    }

    #[test]
    fn test_item_entity_gravity() {
        let entity = ItemEntity::new(1);
        entity.base.set_flag(EntityFlag::HasGravity, true);

        // Not on ground and not in water - should have gravity
        assert!((entity.get_gravity() - 0.04).abs() < 0.001);

        // On ground - no gravity
        entity.base.set_on_ground(true);
        assert!((entity.get_gravity() - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_items_visually_equal() {
        let item1 = ItemData {
            runtime_id: 1,
            damage: 0,
            count: 10,
            net_id: 0,
            nbt_data: vec![],
            can_place: vec![],
            can_break: vec![],
            block_runtime_id: 0,
            blocking_ticks: 0,
        };

        let mut item2 = item1.clone();
        item2.count = 20; // Different count

        // Should be visually equal (count doesn't matter)
        assert!(items_visually_equal(&item1, &item2));

        // Different runtime_id - not equal
        let mut item3 = item1.clone();
        item3.runtime_id = 2;
        assert!(!items_visually_equal(&item1, &item3));
    }

    #[test]
    fn test_bedrock_entity_type() {
        let entity = ItemEntity::new(1);
        assert_eq!(entity.bedrock_entity_type(), "minecraft:item");
    }
}
