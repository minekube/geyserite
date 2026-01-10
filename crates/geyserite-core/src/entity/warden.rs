//! Warden entity - the Deep Dark guardian
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/WardenEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/WardenEntity.java
//!
//! The Warden is a powerful hostile mob in the Deep Dark.

use std::sync::atomic::{AtomicI32, AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;
use super::throwable::Tickable;

/// Entity data type ID for heartbeat interval
const ENTITY_DATA_HEARTBEAT_INTERVAL_TICKS: u32 = 89; // EntityDataTypes.HEARTBEAT_INTERVAL_TICKS

/// Pose types for warden entity
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WardenPose {
    Standing,
    Digging,
    Emerging,
    Roaring,
    Sniffing,
}

/// Warden entity
///
/// The Warden is a powerful boss-like mob that responds to vibrations.
pub struct WardenEntity {
    /// The monster entity this warden wraps
    monster: MonsterEntity,
    /// Heartbeat delay in ticks
    heartbeat_delay: AtomicI32,
    /// Tick counter for heartbeat sound
    tick_count: AtomicI32,
    /// Duration of sonic boom effect
    sonic_boom_tick_duration: AtomicI32,
    /// Whether the warden is silent
    silent: AtomicBool,
}

impl WardenEntity {
    /// Create a new warden entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:warden"),
            heartbeat_delay: AtomicI32::new(40),
            tick_count: AtomicI32::new(0),
            sonic_boom_tick_duration: AtomicI32::new(0),
            silent: AtomicBool::new(false),
        };
        entity.init_warden();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:warden", position),
            heartbeat_delay: AtomicI32::new(40),
            tick_count: AtomicI32::new(0),
            sonic_boom_tick_duration: AtomicI32::new(0),
            silent: AtomicBool::new(false),
        };
        entity.init_warden();
        entity
    }

    /// Initialize warden metadata
    fn init_warden(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.monster.base().set_entity_data(
            ENTITY_DATA_HEARTBEAT_INTERVAL_TICKS,
            EntityDataValue::Int(40),
        );
    }

    /// Set pose from Java metadata
    ///
    /// Based on Java's setPose(Pose).
    pub fn set_pose(&self, pose: WardenPose) {
        self.monster.base().set_flag(EntityFlag::Digging, pose == WardenPose::Digging);
        self.monster.base().set_flag(EntityFlag::Emerging, pose == WardenPose::Emerging);
        self.monster.base().set_flag(EntityFlag::Roaring, pose == WardenPose::Roaring);
        self.monster.base().set_flag(EntityFlag::Sniffing, pose == WardenPose::Sniffing);
    }

    /// Set anger level from Java metadata
    ///
    /// Based on Java's setAngerLevel(IntEntityMetadata).
    pub fn set_anger_level(&self, anger: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let anger_normalized = (anger as f32 / 80.0).clamp(0.0, 1.0);
        let new_delay = 40 - (anger_normalized * 30.0) as i32;
        self.heartbeat_delay.store(new_delay, Ordering::Relaxed);

        self.monster.base().set_entity_data(
            ENTITY_DATA_HEARTBEAT_INTERVAL_TICKS,
            EntityDataValue::Int(new_delay),
        );
    }

    /// Get current heartbeat delay
    pub fn heartbeat_delay(&self) -> i32 {
        self.heartbeat_delay.load(Ordering::Relaxed)
    }

    /// Set whether the warden is silent
    pub fn set_silent(&self, silent: bool) {
        self.silent.store(silent, Ordering::Relaxed);
    }

    /// Check if the warden is silent
    pub fn is_silent(&self) -> bool {
        self.silent.load(Ordering::Relaxed)
    }

    /// Trigger sonic boom attack
    ///
    /// Based on Java's onSonicBoom().
    pub fn on_sonic_boom(&self) {
        self.monster.base().set_flag(EntityFlag::SonicBoom, true);
        self.sonic_boom_tick_duration.store(3 * 20, Ordering::Relaxed); // 3 seconds
    }

    /// Check if sonic boom is active
    pub fn is_sonic_boom_active(&self) -> bool {
        self.sonic_boom_tick_duration.load(Ordering::Relaxed) > 0
    }

    /// Check if this is an enemy (always true for warden)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Tickable for WardenEntity {
    fn tick(&self, session: &crate::session::GeyserSession) {
        let tick = self.tick_count.fetch_add(1, Ordering::Relaxed) + 1;
        let delay = self.heartbeat_delay.load(Ordering::Relaxed);

        // Play heartbeat sound
        // Java: We have to do these calculations because they're clientside on Java Edition
        // but we mute entities to prevent hearing their step sounds
        if tick % delay == 0 && !self.is_silent() {
            use bedrock_protocol_rs::packet::{PlaySoundPacket};
        use bedrock_protocol_rs::types::Vector3f as SoundVec3f;
            use rand::Rng;

            let mut rng = rand::thread_rng();
            let position = self.position();

            let packet = PlaySoundPacket::new(
                "mob.warden.heartbeat",
                SoundVec3f::new(position.x, position.y, position.z),
                1.0, // volume
                (rng.gen::<f32>() - rng.gen::<f32>()) * 0.2 + 1.0, // pitch variation
            );
            session.send_packet(&packet);
        }

        // Handle sonic boom duration
        let duration = self.sonic_boom_tick_duration.load(Ordering::Relaxed);
        if duration > 0 {
            let new_duration = self.sonic_boom_tick_duration.fetch_sub(1, Ordering::Relaxed) - 1;
            if new_duration <= 0 {
                self.monster.base().set_flag(EntityFlag::SonicBoom, false);
            }
        }
    }
}

impl Leashable for WardenEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for WardenEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:warden"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_warden_creation() {
        let warden = WardenEntity::new(123);
        assert_eq!(warden.geyser_id(), 123);
        assert_eq!(warden.bedrock_entity_type(), "minecraft:warden");
        assert!(warden.is_enemy());
        assert!(!warden.can_be_leashed());
        assert_eq!(warden.heartbeat_delay(), 40);
    }

    #[test]
    fn test_warden_pose() {
        let warden = WardenEntity::new(1);

        warden.set_pose(WardenPose::Roaring);
        assert!(warden.monster.base().get_flag(EntityFlag::Roaring));
        assert!(!warden.monster.base().get_flag(EntityFlag::Sniffing));

        warden.set_pose(WardenPose::Sniffing);
        assert!(!warden.monster.base().get_flag(EntityFlag::Roaring));
        assert!(warden.monster.base().get_flag(EntityFlag::Sniffing));
    }

    #[test]
    fn test_warden_anger_level() {
        let warden = WardenEntity::new(1);

        // Max anger (80) should reduce delay to 10
        warden.set_anger_level(80);
        assert_eq!(warden.heartbeat_delay(), 10);

        // No anger should keep delay at 40
        warden.set_anger_level(0);
        assert_eq!(warden.heartbeat_delay(), 40);

        // Half anger (40) should set delay to 25
        warden.set_anger_level(40);
        assert_eq!(warden.heartbeat_delay(), 25);
    }

    #[test]
    fn test_warden_sonic_boom() {
        let warden = WardenEntity::new(1);

        warden.on_sonic_boom();
        assert!(warden.is_sonic_boom_active());
        assert!(warden.monster.base().get_flag(EntityFlag::SonicBoom));
    }

    #[test]
    fn test_warden_heartbeat_metadata() {
        let warden = WardenEntity::new(1);

        let data = warden.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_HEARTBEAT_INTERVAL_TICKS),
            Some(EntityDataValue::Int(40))
        ));
    }

    #[test]
    fn test_warden_with_position() {
        let pos = Vec3f::new(-100.0, -40.0, 50.0);
        let warden = WardenEntity::with_position(333, pos);
        assert_eq!(warden.position().x, -100.0);
        assert_eq!(warden.position().y, -40.0);
        assert_eq!(warden.position().z, 50.0);
    }
}
