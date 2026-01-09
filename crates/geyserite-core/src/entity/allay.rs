//! Allay entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AllayEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/AllayEntity.java
//!
//! Allays are friendly mobs that collect items and deliver them to players.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Allay entity
///
/// Allays are flying mobs that collect and deliver items.
pub struct AllayEntity {
    /// The mob entity this allay wraps
    mob: MobEntity,
    /// Whether the allay can duplicate
    can_duplicate: AtomicBool,
    /// Whether the allay is dancing
    is_dancing: AtomicBool,
}

impl AllayEntity {
    /// Create a new allay entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, "minecraft:allay"),
            can_duplicate: AtomicBool::new(false),
            is_dancing: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:allay", position),
            can_duplicate: AtomicBool::new(false),
            is_dancing: AtomicBool::new(false),
        }
    }

    /// Set dancing state
    pub fn set_dancing(&self, dancing: bool) {
        self.is_dancing.store(dancing, Ordering::Relaxed);
        self.mob.base().set_flag(EntityFlag::Dancing, dancing);
    }

    /// Check if dancing
    pub fn is_dancing(&self) -> bool {
        self.is_dancing.load(Ordering::Relaxed)
    }

    /// Set can duplicate state
    pub fn set_can_duplicate(&self, can_duplicate: bool) {
        self.can_duplicate.store(can_duplicate, Ordering::Relaxed);
    }

    /// Check if can duplicate
    pub fn can_duplicate(&self) -> bool {
        self.can_duplicate.load(Ordering::Relaxed)
    }

    /// Get the mob entity
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }
}

impl Leashable for AllayEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for AllayEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:allay"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allay_creation() {
        let allay = AllayEntity::new(1);
        assert!(!allay.is_dancing());
        assert!(!allay.can_duplicate());
    }

    #[test]
    fn test_allay_dancing() {
        let allay = AllayEntity::new(1);
        allay.set_dancing(true);
        assert!(allay.is_dancing());
        allay.set_dancing(false);
        assert!(!allay.is_dancing());
    }

    #[test]
    fn test_allay_can_duplicate() {
        let allay = AllayEntity::new(1);
        allay.set_can_duplicate(true);
        assert!(allay.can_duplicate());
    }
}
