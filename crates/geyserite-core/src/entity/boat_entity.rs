//! Boat entity
//!
//! Ported from: org/geysermc/geyser/entity/type/BoatEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/BoatEntity.java
//!
//! Boats are rideable vehicles that float on water.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::RwLock;

/// Buoyancy data for boats to work on water
pub const BUOYANCY_DATA: &str = r#"{"apply_gravity":true,"base_buoyancy":1.0,"big_wave_probability":0.02999999932944775,"big_wave_speed":10.0,"drag_down_on_buoyancy_removed":0.0,"liquid_blocks":["minecraft:water","minecraft:flowing_water"],"simulate_waves":false}"#;

/// Rowing animation speed
pub const ROWING_SPEED: f32 = 0.04;

/// Boat wood variants (ordered by Bedrock ordinal)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum BoatVariant {
    #[default]
    Oak = 0,
    Spruce = 1,
    Birch = 2,
    Jungle = 3,
    Acacia = 4,
    DarkOak = 5,
    Mangrove = 6,
    Bamboo = 7,
    Cherry = 8,
    PaleOak = 9,
}

impl BoatVariant {
    /// Get variant from ordinal
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => BoatVariant::Oak,
            1 => BoatVariant::Spruce,
            2 => BoatVariant::Birch,
            3 => BoatVariant::Jungle,
            4 => BoatVariant::Acacia,
            5 => BoatVariant::DarkOak,
            6 => BoatVariant::Mangrove,
            7 => BoatVariant::Bamboo,
            8 => BoatVariant::Cherry,
            9 => BoatVariant::PaleOak,
            _ => BoatVariant::Oak,
        }
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> i32 {
        *self as i32
    }

    /// Get the item name for this boat variant
    pub fn item_name(&self) -> &'static str {
        match self {
            BoatVariant::Oak => "minecraft:oak_boat",
            BoatVariant::Spruce => "minecraft:spruce_boat",
            BoatVariant::Birch => "minecraft:birch_boat",
            BoatVariant::Jungle => "minecraft:jungle_boat",
            BoatVariant::Acacia => "minecraft:acacia_boat",
            BoatVariant::DarkOak => "minecraft:dark_oak_boat",
            BoatVariant::Mangrove => "minecraft:mangrove_boat",
            BoatVariant::Bamboo => "minecraft:bamboo_raft",
            BoatVariant::Cherry => "minecraft:cherry_boat",
            BoatVariant::PaleOak => "minecraft:pale_oak_boat",
        }
    }
}

/// Boat entity
pub struct BoatEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Boat variant (wood type)
    variant: BoatVariant,
    /// Is paddling left
    is_paddling_left: AtomicBool,
    /// Is paddling right
    is_paddling_right: AtomicBool,
    /// Paddle time left (for animation)
    paddle_time_left: RwLock<f32>,
    /// Paddle time right (for animation)
    paddle_time_right: RwLock<f32>,
    /// Leash holder Bedrock entity ID
    leash_holder_bedrock_id: AtomicI64,
    /// Tick toggle (run every other tick)
    do_tick: AtomicBool,
}

impl BoatEntity {
    /// Create a new boat entity
    pub fn new(geyser_id: u64, variant: BoatVariant) -> Self {
        Self {
            geyser_id,
            variant,
            is_paddling_left: AtomicBool::new(false),
            is_paddling_right: AtomicBool::new(false),
            paddle_time_left: RwLock::new(0.0),
            paddle_time_right: RwLock::new(0.0),
            leash_holder_bedrock_id: AtomicI64::new(-1),
            do_tick: AtomicBool::new(false),
        }
    }

    /// Get boat variant
    pub fn variant(&self) -> BoatVariant {
        self.variant
    }

    /// Set paddling left state
    pub fn set_paddling_left(&self, paddling: bool) {
        self.is_paddling_left.store(paddling, Ordering::Relaxed);
        if !paddling {
            *self.paddle_time_left.write().unwrap() = 0.0;
        }
    }

    /// Set paddling right state
    pub fn set_paddling_right(&self, paddling: bool) {
        self.is_paddling_right.store(paddling, Ordering::Relaxed);
        if !paddling {
            *self.paddle_time_right.write().unwrap() = 0.0;
        }
    }

    /// Get left paddle time
    pub fn paddle_time_left(&self) -> f32 {
        *self.paddle_time_left.read().unwrap()
    }

    /// Get right paddle time
    pub fn paddle_time_right(&self) -> f32 {
        *self.paddle_time_right.read().unwrap()
    }

    /// Tick the boat (for paddle animation)
    ///
    /// Returns true if metadata was updated
    pub fn tick(&self) -> bool {
        // Toggle tick state (run every other tick)
        let do_tick = !self.do_tick.load(Ordering::Relaxed);
        self.do_tick.store(do_tick, Ordering::Relaxed);
        
        if !do_tick {
            return false;
        }

        let mut updated = false;

        if self.is_paddling_left.load(Ordering::Relaxed) {
            let mut time = self.paddle_time_left.write().unwrap();
            *time += ROWING_SPEED;
            updated = true;
        }

        if self.is_paddling_right.load(Ordering::Relaxed) {
            let mut time = self.paddle_time_right.write().unwrap();
            *time += ROWING_SPEED;
            updated = true;
        }

        updated
    }

    /// Set leash holder Bedrock entity ID
    pub fn set_leash_holder_bedrock_id(&self, id: i64) {
        self.leash_holder_bedrock_id.store(id, Ordering::Relaxed);
    }

    /// Get leash holder Bedrock entity ID
    pub fn leash_holder_bedrock_id(&self) -> i64 {
        self.leash_holder_bedrock_id.load(Ordering::Relaxed)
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
    fn test_boat_variant() {
        assert_eq!(BoatVariant::Oak.ordinal(), 0);
        assert_eq!(BoatVariant::from_ordinal(5), BoatVariant::DarkOak);
        assert_eq!(BoatVariant::from_ordinal(100), BoatVariant::Oak);
    }

    #[test]
    fn test_boat_item_name() {
        assert_eq!(BoatVariant::Oak.item_name(), "minecraft:oak_boat");
        assert_eq!(BoatVariant::Bamboo.item_name(), "minecraft:bamboo_raft");
    }

    #[test]
    fn test_paddle_animation() {
        let boat = BoatEntity::new(1, BoatVariant::Oak);
        boat.set_paddling_left(true);
        
        // First tick - runs on odd ticks (do_tick starts false, becomes true)
        let first_result = boat.tick();
        // Second tick - no update (toggle back)
        let second_result = boat.tick();
        
        // One of the ticks should update
        assert!(first_result || second_result);
        assert!(boat.paddle_time_left() > 0.0);
    }

    #[test]
    fn test_paddle_reset() {
        let boat = BoatEntity::new(1, BoatVariant::Birch);
        boat.set_paddling_left(true);
        boat.tick();
        boat.tick();
        
        assert!(boat.paddle_time_left() > 0.0);
        
        boat.set_paddling_left(false);
        assert!((boat.paddle_time_left() - 0.0).abs() < f32::EPSILON);
    }
}
