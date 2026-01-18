//! Ender Dragon entity - the End boss
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/EnderDragonEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/EnderDragonEntity.java
//!
//! The Ender Dragon is a boss mob in The End dimension.

use std::sync::atomic::{AtomicI32, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Dragon phase: Hovering
const PHASE_HOVERING: i32 = 10;

/// Dragon phase: Sitting flaming
const PHASE_SITTING_FLAMING: i32 = 5;

/// Dragon phase: Sitting scanning
const PHASE_SITTING_SCANNING: i32 = 6;

/// Dragon phase: Sitting attacking
const PHASE_SITTING_ATTACKING: i32 = 7;

/// Dragon phase: Dying
const PHASE_DYING: i32 = 9;

/// Segment for the dragon's body history
#[derive(Debug, Clone, Copy, Default)]
pub struct DragonSegment {
    /// Head yaw angle
    pub yaw: f32,
    /// Y position
    pub y: f32,
}

/// Ender Dragon entity
///
/// The Ender Dragon is a large boss mob with multiple hitbox parts.
pub struct EnderDragonEntity {
    /// The mob entity this dragon wraps
    mob: MobEntity,
    /// Current phase (0-10)
    phase: AtomicI32,
    /// Ticks since phase started
    phase_ticks: AtomicI32,
    /// Segment history for body animation (circular buffer)
    segment_history: parking_lot::RwLock<[DragonSegment; 19]>,
    /// Latest segment index in the circular buffer
    latest_segment: AtomicI32,
}

impl EnderDragonEntity {
    /// Create a new ender dragon entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            mob: MobEntity::new(geyser_id, "minecraft:ender_dragon"),
            phase: AtomicI32::new(0),
            phase_ticks: AtomicI32::new(0),
            segment_history: parking_lot::RwLock::new([DragonSegment::default(); 19]),
            latest_segment: AtomicI32::new(-1),
        };
        entity.init_dragon();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:ender_dragon", position),
            phase: AtomicI32::new(0),
            phase_ticks: AtomicI32::new(0),
            segment_history: parking_lot::RwLock::new([DragonSegment::default(); 19]),
            latest_segment: AtomicI32::new(-1),
        };
        entity.init_dragon();
        entity
    }

    /// Initialize dragon flags
    fn init_dragon(&mut self) {
        self.mob.base().set_flag(EntityFlag::FireImmune, true);
    }

    /// Set the dragon's phase from Java metadata
    ///
    /// Based on Java's setPhase(IntEntityMetadata).
    pub fn set_phase(&self, phase: i32) {
        self.phase.store(phase, Ordering::Relaxed);
        self.phase_ticks.store(0, Ordering::Relaxed);
        self.mob.base().set_flag(EntityFlag::Sitting, self.is_sitting());
    }

    /// Get the current phase
    pub fn phase(&self) -> i32 {
        self.phase.load(Ordering::Relaxed)
    }

    /// Check if the dragon is hovering
    pub fn is_hovering(&self) -> bool {
        self.phase() == PHASE_HOVERING
    }

    /// Check if the dragon is sitting
    pub fn is_sitting(&self) -> bool {
        let phase = self.phase();
        phase == PHASE_SITTING_FLAMING || phase == PHASE_SITTING_SCANNING || phase == PHASE_SITTING_ATTACKING
    }

    /// Check if the dragon is dying
    pub fn is_dying(&self) -> bool {
        self.phase() == PHASE_DYING
    }

    /// Push a new segment to the history
    pub fn push_segment(&self, yaw: f32, y: f32) {
        let mut history = self.segment_history.write();
        let next_idx = (self.latest_segment.load(Ordering::Relaxed) + 1) % history.len() as i32;
        let idx = next_idx as usize;
        history[idx] = DragonSegment { yaw, y };
        self.latest_segment.store(next_idx, Ordering::Relaxed);
    }

    /// Get a segment from the history
    ///
    /// # Arguments
    /// * `ticks_ago` - Number of ticks in the past
    pub fn get_segment(&self, ticks_ago: i32) -> DragonSegment {
        let history = self.segment_history.read();
        let len = history.len() as i32;
        let mut idx = (self.latest_segment.load(Ordering::Relaxed) - ticks_ago) % len;
        if idx < 0 {
            idx += len;
        }
        history[idx as usize]
    }

    /// Check if this is an enemy (always true for dragon)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.mob.base().build_entity_data()
    }
}

impl Leashable for EnderDragonEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for EnderDragonEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:ender_dragon"
    }

    // NOTE: Per upstream 192c7551f, EnderDragon has shouldLerp() returning false.
    // This is handled in the MobEntity/LivingEntity hierarchy when fully implemented.
    // The dragon bypasses position lerping since it manages its own movement via segments.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ender_dragon_creation() {
        let dragon = EnderDragonEntity::new(123);
        assert_eq!(dragon.geyser_id(), 123);
        assert_eq!(dragon.bedrock_entity_type(), "minecraft:ender_dragon");
        assert!(dragon.is_enemy());
        assert!(!dragon.can_be_leashed());
        // Check fire immune flag
        assert!(dragon.mob.base().get_flag(EntityFlag::FireImmune));
    }

    #[test]
    fn test_ender_dragon_phases() {
        let dragon = EnderDragonEntity::new(1);

        // Test hovering
        dragon.set_phase(PHASE_HOVERING);
        assert!(dragon.is_hovering());
        assert!(!dragon.is_sitting());
        assert!(!dragon.is_dying());

        // Test sitting
        dragon.set_phase(PHASE_SITTING_FLAMING);
        assert!(dragon.is_sitting());
        assert!(!dragon.is_hovering());

        // Test dying
        dragon.set_phase(PHASE_DYING);
        assert!(dragon.is_dying());
        assert!(!dragon.is_sitting());
    }

    #[test]
    fn test_ender_dragon_segments() {
        let dragon = EnderDragonEntity::new(1);

        // Push some segments
        dragon.push_segment(0.0, 100.0);
        dragon.push_segment(10.0, 105.0);
        dragon.push_segment(20.0, 110.0);

        // Get most recent segment
        let seg = dragon.get_segment(0);
        assert_eq!(seg.yaw, 20.0);
        assert_eq!(seg.y, 110.0);

        // Get older segment
        let seg = dragon.get_segment(2);
        assert_eq!(seg.yaw, 0.0);
        assert_eq!(seg.y, 100.0);
    }

    #[test]
    fn test_ender_dragon_with_position() {
        let pos = Vec3f::new(0.0, 100.0, 0.0);
        let dragon = EnderDragonEntity::with_position(333, pos);
        assert_eq!(dragon.position().x, 0.0);
        assert_eq!(dragon.position().y, 100.0);
        assert_eq!(dragon.position().z, 0.0);
    }
}
