//! Miscellaneous entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/PaintingEntity.java
//! - org/geysermc/geyser/entity/type/TNTEntity.java
//! - org/geysermc/geyser/entity/type/ExpOrbEntity.java
//! - org/geysermc/geyser/entity/type/FireworkEntity.java
//! - org/geysermc/geyser/entity/type/DisplayBaseEntity.java
//! - org/geysermc/geyser/entity/type/ItemEntity.java
//! - org/geysermc/geyser/entity/type/LeashKnotEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::hanging::HangingDirection;

/// Painting entity offset for wall positioning
pub const PAINTING_OFFSET: f64 = -0.46875;

/// Painting entity
///
/// Ported from: PaintingEntity.java
pub struct PaintingEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Painting variant/type ID from registry
    painting_id: AtomicI32,
    /// Direction the painting faces
    direction: AtomicI32,
    /// Whether the entity is valid (spawned)
    valid: AtomicBool,
}

impl PaintingEntity {
    /// Create a new painting entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            painting_id: AtomicI32::new(-1),
            direction: AtomicI32::new(HangingDirection::South.ordinal()),
            valid: AtomicBool::new(false),
        }
    }

    /// Set painting type ID
    pub fn set_painting_id(&self, id: i32) {
        self.painting_id.store(id, Ordering::Relaxed);
    }

    /// Get painting type ID
    pub fn painting_id(&self) -> i32 {
        self.painting_id.load(Ordering::Relaxed)
    }

    /// Set direction
    pub fn set_direction(&self, direction: HangingDirection) {
        self.direction.store(direction.ordinal(), Ordering::Relaxed);
    }

    /// Get direction
    pub fn direction(&self) -> HangingDirection {
        HangingDirection::from_ordinal(self.direction.load(Ordering::Relaxed))
    }

    /// Check if the painting has been spawned
    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Relaxed)
    }

    /// Mark as valid (spawned)
    pub fn set_valid(&self, valid: bool) {
        self.valid.store(valid, Ordering::Relaxed);
    }

    /// Get Bedrock direction ID (0=south, 1=west, 2=north, 3=east)
    pub fn bedrock_direction(&self) -> i32 {
        match self.direction() {
            HangingDirection::South => 0,
            HangingDirection::West => 1,
            HangingDirection::North => 2,
            HangingDirection::East => 3,
            _ => 0,
        }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// TNT entity (primed TNT)
///
/// Ported from: TNTEntity.java
pub struct TntEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Current fuse tick
    current_tick: AtomicI32,
}

impl TntEntity {
    /// Create a new TNT entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            current_tick: AtomicI32::new(0),
        }
    }

    /// Set the fuse length
    pub fn set_fuse_length(&self, ticks: i32) {
        self.current_tick.store(ticks, Ordering::Relaxed);
    }

    /// Get the current fuse tick
    pub fn fuse_tick(&self) -> i32 {
        self.current_tick.load(Ordering::Relaxed)
    }

    /// Tick the TNT entity
    ///
    /// Returns true if metadata should be updated (every 5 ticks)
    pub fn tick(&self) -> bool {
        let tick = self.current_tick.load(Ordering::Relaxed);
        if tick == 0 {
            return false;
        }

        let should_update = tick % 5 == 0;
        self.current_tick.fetch_sub(1, Ordering::Relaxed);
        should_update
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Experience orb entity
///
/// Ported from: ExpOrbEntity.java
pub struct ExpOrbEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Experience amount
    experience: AtomicI32,
}

impl ExpOrbEntity {
    /// Create a new experience orb
    pub fn new(geyser_id: u64, experience: i32) -> Self {
        Self {
            geyser_id,
            experience: AtomicI32::new(experience),
        }
    }

    /// Get experience amount
    pub fn experience(&self) -> i32 {
        self.experience.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Firework rocket entity
///
/// Ported from: FireworkEntity.java
pub struct FireworkEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Whether the firework is attached to the session player (for elytra boosting)
    attached_to_session: AtomicBool,
}

impl FireworkEntity {
    /// Create a new firework entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            attached_to_session: AtomicBool::new(false),
        }
    }

    /// Set whether attached to the player for gliding
    pub fn set_attached_to_session(&self, attached: bool) {
        self.attached_to_session.store(attached, Ordering::Relaxed);
    }

    /// Check if attached to player
    pub fn is_attached_to_session(&self) -> bool {
        self.attached_to_session.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Display entity base type
///
/// Ported from: DisplayBaseEntity.java
pub struct DisplayBaseEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Base translation offset
    translation: std::sync::RwLock<Option<(f32, f32, f32)>>,
}

impl DisplayBaseEntity {
    /// Create a new display base entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            translation: std::sync::RwLock::new(None),
        }
    }

    /// Set translation offset
    pub fn set_translation(&self, x: f32, y: f32, z: f32) {
        *self.translation.write().unwrap() = Some((x, y, z));
    }

    /// Get translation offset
    pub fn translation(&self) -> Option<(f32, f32, f32)> {
        *self.translation.read().unwrap()
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Item entity (dropped item in the world)
///
/// Ported from: ItemEntity.java
pub struct ItemEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Water level at item position (-1 = not in water, 0+ = water level)
    water_level: AtomicI32,
}

impl ItemEntity {
    /// Item gravity constant
    pub const GRAVITY: f32 = 0.04;
    /// Item base drag constant
    pub const BASE_DRAG: f32 = 0.98;

    /// Create a new item entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            water_level: AtomicI32::new(-1),
        }
    }

    /// Set the water level at the item position
    pub fn set_water_level(&self, level: i32) {
        self.water_level.store(level, Ordering::Relaxed);
    }

    /// Get the water level
    pub fn water_level(&self) -> i32 {
        self.water_level.load(Ordering::Relaxed)
    }

    /// Check if the item is in water
    pub fn is_in_water(&self) -> bool {
        self.water_level() != -1
    }

    /// Get gravity for physics calculations
    pub fn get_gravity(&self, has_gravity: bool, is_on_ground: bool) -> f32 {
        if has_gravity && !is_on_ground && !self.is_in_water() {
            Self::GRAVITY
        } else {
            0.0
        }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Leash knot entity (tied to fence posts)
///
/// Ported from: LeashKnotEntity.java
pub struct LeashKnotEntity {
    /// Geyser entity ID
    geyser_id: u64,
}

impl LeashKnotEntity {
    /// Position offset for leash knot placement
    pub const OFFSET: (f32, f32, f32) = (0.5, 0.25, 0.5);

    /// Create a new leash knot entity
    pub fn new(geyser_id: u64) -> Self {
        Self { geyser_id }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_painting_direction() {
        let painting = PaintingEntity::new(1);
        assert_eq!(painting.direction(), HangingDirection::South);
        assert_eq!(painting.bedrock_direction(), 0);
        
        painting.set_direction(HangingDirection::North);
        assert_eq!(painting.direction(), HangingDirection::North);
        assert_eq!(painting.bedrock_direction(), 2);
    }

    #[test]
    fn test_tnt_tick() {
        let tnt = TntEntity::new(1);
        tnt.set_fuse_length(80);
        
        // Tick count should decrease
        assert!(tnt.tick());
        assert_eq!(tnt.fuse_tick(), 79);
    }

    #[test]
    fn test_exp_orb() {
        let orb = ExpOrbEntity::new(1, 100);
        assert_eq!(orb.experience(), 100);
    }

    #[test]
    fn test_firework() {
        let firework = FireworkEntity::new(1);
        assert!(!firework.is_attached_to_session());
        
        firework.set_attached_to_session(true);
        assert!(firework.is_attached_to_session());
    }
}
