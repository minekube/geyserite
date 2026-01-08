//! Throwable entity type (projectiles)
//!
//! Ported from: org/geysermc/geyser/entity/type/ThrowableEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ThrowableEntity.java
//!
//! Used as a base class for any object-like entity that moves as a projectile.
//! Implements client-side physics simulation to smooth out movement between
//! server position updates.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::definitions::JavaEntityType;
use crate::session::GeyserSession;

/// Trait for entities that need per-tick updates
///
/// Ported from: org/geysermc/geyser/entity/type/Tickable.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Tickable.java
///
/// By default, the Java server runs at 20 TPS, 50 milliseconds for each tick.
pub trait Tickable: Send + Sync {
    /// Called every tick regardless of frozen state
    ///
    /// Used for updating things that are always client-side updated on Java,
    /// regardless of if the server is frozen or not.
    fn draw_tick(&self, _session: &GeyserSession) {
        // Default no-op
    }

    /// Called each game tick when the game is not frozen
    fn tick(&self, session: &GeyserSession);
}

/// Base entity for throwable projectiles
///
/// Handles client-side physics simulation. Java clients assume the next
/// positions of moving items based on motion vectors, but Bedrock needs
/// to be explicitly told positions.
pub struct ThrowableEntity {
    /// Base entity data
    base: EntityBase,

    /// Entity type for gravity/drag calculations
    entity_type: JavaEntityType,

    /// Last known Java server position (used for relative movement)
    last_java_position: RwLock<Vec3f>,
}

impl ThrowableEntity {
    /// Create a new throwable entity
    pub fn new(geyser_id: u64, entity_type: JavaEntityType) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            entity_type,
            last_java_position: RwLock::new(Vec3f::zero()),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: JavaEntityType, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id, entity_type);
        entity.base.set_position(position);
        *entity.last_java_position.write() = position;
        entity
    }

    /// Get entity type
    pub fn entity_type(&self) -> JavaEntityType {
        self.entity_type
    }

    /// Get the gravity for this entity type
    ///
    /// Used for applying gravity while the entity is in motion.
    pub fn get_gravity(&self) -> f32 {
        if self.base.get_flag(EntityFlag::HasGravity) {
            match self.entity_type {
                // LingeringPotion and Potion (splash potion)
                JavaEntityType::LingeringPotion | JavaEntityType::Potion => 0.05,
                JavaEntityType::ExperienceBottle => 0.07,
                JavaEntityType::Fireball | JavaEntityType::ShulkerBullet => 0.0,
                JavaEntityType::Snowball
                | JavaEntityType::Egg
                | JavaEntityType::EnderPearl => 0.03,
                JavaEntityType::LlamaSpit => 0.06,
                _ => 0.0,
            }
        } else {
            0.0
        }
    }

    /// Check if this entity is currently in water
    ///
    /// Checks the block at the entity's position for water level.
    /// Ported from: ThrowableEntity.isInWater()
    pub fn is_in_water(&self, session: &GeyserSession) -> bool {
        use crate::level::block::get_water_level;

        let pos = self.base.position();
        let block_x = pos.x.floor() as i32;
        let block_y = pos.y.floor() as i32;
        let block_z = pos.z.floor() as i32;

        let block_state = session
            .chunk_cache()
            .read()
            .get_block_at(block_x, block_y, block_z);

        get_water_level(block_state) != -1
    }

    /// Get the drag multiplier for this entity type
    ///
    /// The drag is multiplied against motion each tick.
    /// In water, drag is 0.8 regardless of entity type.
    /// Ported from: ThrowableEntity.getDrag()
    pub fn get_drag(&self, session: &GeyserSession) -> f32 {
        // In water, drag is 0.8
        if self.is_in_water(session) {
            return 0.8;
        }

        match self.entity_type {
            // Potion = splash potion
            JavaEntityType::LingeringPotion
            | JavaEntityType::Potion
            | JavaEntityType::ExperienceBottle
            | JavaEntityType::Snowball
            | JavaEntityType::Egg
            | JavaEntityType::EnderPearl
            | JavaEntityType::LlamaSpit => 0.99,
            JavaEntityType::Fireball
            | JavaEntityType::SmallFireball
            | JavaEntityType::DragonFireball => 0.95,
            JavaEntityType::ShulkerBullet => 1.0,
            _ => 1.0,
        }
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
            session.entity_cache().write().remove_entity_by_geyser_id(geyser_id);
            self.despawn_entity(session);

            tracing::trace!("Throwable entity {} removed in void", geyser_id);
            true
        } else {
            false
        }
    }

    /// Move the entity with immediate client update
    ///
    /// Sends a MoveEntityDeltaPacket to update the client position.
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

        let mut packet = MoveEntityDeltaPacket::new(self.base.geyser_id());

        if on_ground {
            packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }
        self.base.set_on_ground(on_ground);

        if teleported {
            packet.set_flag(MoveEntityDeltaFlag::Teleporting, true);
        }

        // Only set flags for changed values
        let current_pos = self.base.position();

        if current_pos.x != position.x {
            packet.set_flag(MoveEntityDeltaFlag::HasX, true);
            packet.x = position.x;
        }
        if current_pos.y != position.y {
            packet.set_flag(MoveEntityDeltaFlag::HasY, true);
            packet.y = position.y;
        }
        if current_pos.z != position.z {
            packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
            packet.z = position.z;
        }
        self.base.set_position(position);

        let current_yaw = self.base.yaw();
        let current_pitch = self.base.pitch();
        let current_head_yaw = self.base.head_yaw();

        if current_yaw != yaw {
            packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            packet.yaw = yaw;
            self.base.set_yaw(yaw);
        }
        if current_pitch != pitch {
            packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            packet.pitch = pitch;
            self.base.set_pitch(pitch);
        }
        if current_head_yaw != head_yaw {
            packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            packet.head_yaw = head_yaw;
            self.base.set_head_yaw(head_yaw);
        }

        // Only send if there are changes
        if packet.flags != 0 {
            session.send_packet(&packet);
        }
    }

    /// Move relative to last Java position
    ///
    /// Called when the server sends relative movement packets.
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
    ///
    /// Called when the server sends absolute position packets.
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
        self.move_absolute_immediate(session, position, yaw, pitch, head_yaw, on_ground, teleported);
        *self.last_java_position.write() = self.base.position();
    }

    /// Despawn the entity
    ///
    /// For ender pearls, also spawns teleport particles.
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{LevelEventPacket, RemoveEntityPacket, Vector3f};

        if self.entity_type == JavaEntityType::EnderPearl {
            // Spawn teleport particles
            const PARTICLE_TELEPORT: i32 = 2006; // LevelEvent.PARTICLE_TELEPORT
            let pos = self.base.position();
            let particle_packet = LevelEventPacket::new(
                PARTICLE_TELEPORT,
                Vector3f::new(pos.x, pos.y, pos.z),
                0,
            );
            session.send_packet(&particle_packet);
        }

        // Remove entity
        let remove_packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&remove_packet);
        self.base.set_valid(false);
    }
}

impl Tickable for ThrowableEntity {
    /// Update entity position based on motion vectors
    ///
    /// Called each game tick to simulate client-side physics.
    fn tick(&self, session: &GeyserSession) {
        if self.removed_in_void(session) {
            return;
        }

        let motion = self.base.motion();
        let position = self.base.position();
        let new_pos = position.add(motion);

        // Update position
        self.move_absolute_immediate(
            session,
            new_pos,
            self.base.yaw(),
            self.base.pitch(),
            self.base.head_yaw(),
            self.base.is_on_ground(),
            false,
        );

        // Apply physics
        let drag = self.get_drag(session);
        let gravity = self.get_gravity();

        // motion = motion * drag - (0, gravity, 0)
        let new_motion = Vec3f::new(
            motion.x * drag,
            motion.y * drag - gravity,
            motion.z * drag,
        );
        self.base.set_motion(new_motion);
    }
}

impl Entity for ThrowableEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // Map Java entity type to Bedrock identifier
        match self.entity_type {
            JavaEntityType::Snowball => "minecraft:snowball",
            JavaEntityType::Egg => "minecraft:egg",
            JavaEntityType::EnderPearl => "minecraft:ender_pearl",
            JavaEntityType::ExperienceBottle => "minecraft:xp_bottle",
            JavaEntityType::Potion => "minecraft:splash_potion",
            JavaEntityType::LingeringPotion => "minecraft:lingering_potion",
            JavaEntityType::Fireball => "minecraft:fireball",
            JavaEntityType::SmallFireball => "minecraft:small_fireball",
            JavaEntityType::DragonFireball => "minecraft:dragon_fireball",
            JavaEntityType::ShulkerBullet => "minecraft:shulker_bullet",
            JavaEntityType::LlamaSpit => "minecraft:llama_spit",
            JavaEntityType::FishingBobber => "minecraft:fishing_hook",
            _ => "minecraft:entity",
        }
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn tick(&self, session: &GeyserSession) {
        // Delegate to Tickable implementation
        Tickable::tick(self, session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_throwable_gravity() {
        let entity = ThrowableEntity::new(1, JavaEntityType::Snowball);
        entity.base.set_flag(EntityFlag::HasGravity, true);
        assert!((entity.get_gravity() - 0.03).abs() < 0.001);

        let fireball = ThrowableEntity::new(2, JavaEntityType::Fireball);
        fireball.base.set_flag(EntityFlag::HasGravity, true);
        assert!((fireball.get_gravity() - 0.0).abs() < 0.001);
    }

    // Note: get_drag() requires a GeyserSession to check if entity is in water.
    // Expected values: snowball=0.99 (0.8 in water), fireball=0.95 (always)
    // See Java: ThrowableEntity.getDrag() for water detection logic.

    #[test]
    fn test_bedrock_entity_type() {
        let snowball = ThrowableEntity::new(1, JavaEntityType::Snowball);
        assert_eq!(snowball.bedrock_entity_type(), "minecraft:snowball");

        let pearl = ThrowableEntity::new(2, JavaEntityType::EnderPearl);
        assert_eq!(pearl.bedrock_entity_type(), "minecraft:ender_pearl");
    }
}
