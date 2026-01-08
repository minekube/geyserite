//! Firework rocket entity
//!
//! Ported from: org/geysermc/geyser/entity/type/FireworkEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/FireworkEntity.java
//!
//! Firework rockets are used for elytra boosting and displays.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, Vec3f};

/// Entity data type ID for display firework NBT
#[allow(dead_code)]
const ENTITY_DATA_DISPLAY_FIREWORK: u32 = 16; // EntityDataTypes.DISPLAY_FIREWORK

/// A very large duration for elytra boosting (Bedrock client doesn't like MAX_VALUE)
const ELYTRA_BOOST_DURATION: i32 = 1_000_000;

/// Firework rocket entity
///
/// Fireworks can be attached to entities (including players) for elytra boosting.
/// When attached to the session player, we send a MovementEffectPacket to enable
/// glide boost that lasts until the firework despawns.
pub struct FireworkEntity {
    /// The base entity
    base: EntityBase,
    /// Whether this firework is attached to the session player
    attached_to_session: AtomicBool,
    /// The attached entity ID (Java entity ID, not Bedrock)
    attached_entity_id: parking_lot::RwLock<Option<i32>>,
}

impl FireworkEntity {
    /// Create a new firework entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            attached_to_session: AtomicBool::new(false),
            attached_entity_id: parking_lot::RwLock::new(None),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            base: EntityBase::with_position(geyser_id, position),
            attached_to_session: AtomicBool::new(false),
            attached_entity_id: parking_lot::RwLock::new(None),
        }
    }

    /// Set the attached entity ID from Java metadata
    ///
    /// Based on Java's setPlayerGliding(EntityMetadata<OptionalInt, ?>).
    /// If the firework becomes attached to the session player, we need to
    /// send elytra boost effect.
    ///
    /// Returns the boost duration to send (0 to stop, positive to start)
    /// and whether the attached state changed.
    pub fn set_attached_entity(&self, entity_id: Option<i32>, session_player_entity_id: i32) -> (i32, bool) {
        let was_attached = self.attached_to_session.load(Ordering::Relaxed);
        *self.attached_entity_id.write() = entity_id;

        if let Some(id) = entity_id {
            if id == session_player_entity_id {
                // Attached to session player - enable long boost
                self.attached_to_session.store(true, Ordering::Relaxed);
                return (ELYTRA_BOOST_DURATION, true);
            }
        }

        // Not attached to session player anymore
        if was_attached {
            self.attached_to_session.store(false, Ordering::Relaxed);
            return (0, true);
        }

        (0, false)
    }

    /// Check if this firework is attached to the session player
    pub fn is_attached_to_session(&self) -> bool {
        self.attached_to_session.load(Ordering::Relaxed)
    }

    /// Get the attached entity ID
    pub fn attached_entity_id(&self) -> Option<i32> {
        *self.attached_entity_id.read()
    }

    /// Handle despawn - returns true if we need to stop elytra boost
    ///
    /// Based on Java's despawnEntity().
    /// We need to stop boosting when this firework despawns if it was
    /// attached to the session player.
    pub fn on_despawn(&self) -> bool {
        if self.attached_to_session.load(Ordering::Relaxed) {
            self.attached_to_session.store(false, Ordering::Relaxed);
            return true;
        }
        false
    }

    /// Set firework display item data
    ///
    /// Based on Java's setFireworkItem(EntityMetadata<ItemStack, ?>).
    /// The item NBT contains firework explosion data that needs to be
    /// translated to Bedrock format.
    ///
    /// Note: The actual NBT data should be the result of translating
    /// the Java firework item components to Bedrock format using the
    /// item translation system.
    pub fn set_firework_item(&self, nbt_bytes: Vec<u8>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // The DISPLAY_FIREWORK data is the firework item NBT as raw bytes
        self.base.set_entity_data(
            ENTITY_DATA_DISPLAY_FIREWORK,
            EntityDataValue::Nbt(nbt_bytes),
        );
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for FireworkEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:fireworks_rocket"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_firework_creation() {
        let firework = FireworkEntity::new(100);
        assert_eq!(firework.geyser_id(), 100);
        assert_eq!(firework.bedrock_entity_type(), "minecraft:fireworks_rocket");
        assert!(!firework.is_attached_to_session());
    }

    #[test]
    fn test_firework_attached_to_player() {
        let firework = FireworkEntity::new(1);
        let session_player_id = 42;

        // Attach to session player
        let (duration, changed) = firework.set_attached_entity(Some(session_player_id), session_player_id);
        assert!(changed);
        assert_eq!(duration, ELYTRA_BOOST_DURATION);
        assert!(firework.is_attached_to_session());
        assert_eq!(firework.attached_entity_id(), Some(session_player_id));

        // Detach
        let (duration, changed) = firework.set_attached_entity(None, session_player_id);
        assert!(changed);
        assert_eq!(duration, 0);
        assert!(!firework.is_attached_to_session());
    }

    #[test]
    fn test_firework_attached_to_other_entity() {
        let firework = FireworkEntity::new(1);
        let session_player_id = 42;
        let other_entity_id = 99;

        // Attach to a different entity
        let (duration, changed) = firework.set_attached_entity(Some(other_entity_id), session_player_id);
        assert!(!changed);
        assert_eq!(duration, 0);
        assert!(!firework.is_attached_to_session());
        assert_eq!(firework.attached_entity_id(), Some(other_entity_id));
    }

    #[test]
    fn test_firework_despawn() {
        let firework = FireworkEntity::new(1);
        let session_player_id = 42;

        // Attach to session player
        firework.set_attached_entity(Some(session_player_id), session_player_id);
        assert!(firework.is_attached_to_session());

        // Despawn should return true (need to stop boost)
        assert!(firework.on_despawn());
        assert!(!firework.is_attached_to_session());

        // Second despawn should return false
        assert!(!firework.on_despawn());
    }

    #[test]
    fn test_firework_despawn_not_attached() {
        let firework = FireworkEntity::new(1);

        // Despawn without being attached should return false
        assert!(!firework.on_despawn());
    }
}
