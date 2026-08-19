//! Boat entity
//!
//! Ported from: org/geysermc/geyser/entity/type/BoatEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/BoatEntity.java
//!
//! Boats are rideable vehicles that float on water.
//! Per upstream 192c7551f, boats override moveAbsolute to bypass lerping
//! and directly send MoveEntityAbsolutePacket.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use crate::session::GeyserSession;

/// Buoyancy data for boats to work on water
pub const BUOYANCY_DATA: &str = r#"{"apply_gravity":true,"base_buoyancy":1.0,"big_wave_probability":0.02999999932944775,"big_wave_speed":10.0,"drag_down_on_buoyancy_removed":0.0,"liquid_blocks":["minecraft:water","minecraft:flowing_water"],"simulate_waves":false}"#;

/// Rowing animation speed
pub const ROWING_SPEED: f32 = 0.04;

/// Boat offset for visual positioning
///
/// Geyser@73a86be08 ("Fix: Boats bugging into ground"): bumped from 0.35 to
/// 0.375 after Java also dropped a hidden `+0.00001` that used to be added to
/// every `EntityDefinition.Builder.offset()` call (previously present to keep
/// entity shadows visible; no longer needed, and combined with the old 0.35 it
/// over-subtracted and glitched boats into the ground). This crate's
/// `EntityDefinition` never carried that hidden epsilon, so the only change
/// needed here is the literal value itself.
const BOAT_OFFSET: f32 = 0.375;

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
///
/// Per upstream 192c7551f, boats override moveAbsolute to bypass lerping.
pub struct BoatEntity {
    /// Base entity data
    base: EntityBase,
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
        let mut entity = Self {
            base: EntityBase::new(geyser_id),
            variant,
            is_paddling_left: AtomicBool::new(false),
            is_paddling_right: AtomicBool::new(false),
            paddle_time_left: RwLock::new(0.0),
            paddle_time_right: RwLock::new(0.0),
            leash_holder_bedrock_id: AtomicI64::new(-1),
            do_tick: AtomicBool::new(false),
        };
        entity.init_boat();
        entity
    }

    /// Create with position (applies offset and rotation adjustment)
    pub fn with_position(geyser_id: u64, variant: BoatVariant, position: Vec3f, yaw: f32) -> Self {
        let entity = Self::new(geyser_id, variant);
        // Apply offset for visual positioning
        let offset_pos = Vec3f::new(position.x, position.y + BOAT_OFFSET, position.z);
        entity.base.set_position(offset_pos);
        // Boats have yaw rotated by 90 degrees
        entity.base.set_yaw(yaw + 90.0);
        entity.base.set_head_yaw(yaw + 90.0);
        entity
    }

    /// Initialize boat flags
    fn init_boat(&mut self) {
        // Without this flag you can't stand on boats
        self.base.set_flag(EntityFlag::Collidable, true);
    }

    /// Get boat variant
    pub fn variant(&self) -> BoatVariant {
        self.variant
    }

    /// Set paddling left state
    pub fn set_paddling_left(&self, paddling: bool) {
        self.is_paddling_left.store(paddling, Ordering::Relaxed);
        if !paddling {
            *self.paddle_time_left.write() = 0.0;
        }
    }

    /// Set paddling right state
    pub fn set_paddling_right(&self, paddling: bool) {
        self.is_paddling_right.store(paddling, Ordering::Relaxed);
        if !paddling {
            *self.paddle_time_right.write() = 0.0;
        }
    }

    /// Get left paddle time
    pub fn paddle_time_left(&self) -> f32 {
        *self.paddle_time_left.read()
    }

    /// Get right paddle time
    pub fn paddle_time_right(&self) -> f32 {
        *self.paddle_time_right.read()
    }

    /// Tick the boat (for paddle animation)
    ///
    /// Returns true if metadata was updated
    pub fn tick_animation(&self) -> bool {
        // Toggle tick state (run every other tick)
        let do_tick = !self.do_tick.load(Ordering::Relaxed);
        self.do_tick.store(do_tick, Ordering::Relaxed);

        if !do_tick {
            return false;
        }

        let mut updated = false;

        if self.is_paddling_left.load(Ordering::Relaxed) {
            let mut time = self.paddle_time_left.write();
            *time += ROWING_SPEED;
            updated = true;
        }

        if self.is_paddling_right.load(Ordering::Relaxed) {
            let mut time = self.paddle_time_right.write();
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

    /// Move the boat without making the adjustments needed to translate from Java
    ///
    /// Based on Java's BoatEntity.moveAbsoluteWithoutAdjustments().
    /// This calls the super implementation (uses lerping if applicable).
    pub fn move_absolute_without_adjustments(&self, position: Vec3f, yaw: f32, on_ground: bool, teleported: bool) {
        self.base.move_absolute_raw(position, yaw, 0.0, yaw, on_ground, teleported);
    }
}

impl Entity for BoatEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:boat"
    }

    /// Override move_absolute to bypass lerping
    ///
    /// Per upstream 192c7551f, boats directly send MoveEntityAbsolutePacket
    /// instead of using the lerping logic.
    fn move_absolute(
        &self,
        position: Vec3f,
        yaw: f32,
        _pitch: f32,
        _head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        session: &GeyserSession,
    ) {
        use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
        use bedrock_protocol_rs::types::Vector3f as BedrockVec3f;

        // Apply offset and rotation adjustment
        let offset_pos = Vec3f::new(position.x, position.y + BOAT_OFFSET, position.z);
        self.base.set_position(offset_pos);
        // Boats have yaw rotated by 90 degrees
        self.base.set_yaw(yaw + 90.0);
        self.base.set_head_yaw(yaw + 90.0);
        self.base.set_on_ground(on_ground);

        // Convert to Bedrock Vector3f
        let rotation = self.base.bedrock_rotation();

        // Directly send packet (bypassing lerping)
        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.base.geyser_id(),
            position: BedrockVec3f::new(offset_pos.x, offset_pos.y, offset_pos.z),
            rotation: BedrockVec3f::new(rotation.x, rotation.y, rotation.z),
            on_ground,
            teleported,
            force_move: false,
        };

        session.send_packet(&packet);
    }

    /// Override move_relative - boats use adjusted yaw
    ///
    /// Per Java BoatEntity.moveRelative, boats call super with adjusted rotation.
    fn move_relative(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        _pitch: f32,
        _head_yaw: f32,
        on_ground: bool,
        _session: &GeyserSession,
    ) {
        // Boats use yaw for both yaw and head_yaw, pitch is 0
        self.base.move_relative_raw(delta_x, delta_y, delta_z, yaw + 90.0, 0.0, yaw + 90.0, on_ground);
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
    fn test_boat_creation() {
        let boat = BoatEntity::new(123, BoatVariant::Oak);
        assert_eq!(boat.geyser_id(), 123);
        assert_eq!(boat.variant(), BoatVariant::Oak);
        assert_eq!(boat.bedrock_entity_type(), "minecraft:boat");
    }

    #[test]
    fn test_boat_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let boat = BoatEntity::with_position(456, BoatVariant::Birch, pos, 45.0);

        // Y should have offset applied (BOAT_OFFSET = 0.375, Geyser@73a86be08)
        assert_eq!(boat.position().x, 10.0);
        assert!((boat.position().y - 64.375).abs() < 0.01);
        assert_eq!(boat.position().z, -20.0);

        // Yaw should be rotated by 90 degrees
        assert!((boat.yaw() - 135.0).abs() < 0.01);
    }

    #[test]
    fn test_paddle_animation() {
        let boat = BoatEntity::new(1, BoatVariant::Oak);
        boat.set_paddling_left(true);

        // First tick - runs on odd ticks (do_tick starts false, becomes true)
        let first_result = boat.tick_animation();
        // Second tick - no update (toggle back)
        let second_result = boat.tick_animation();

        // One of the ticks should update
        assert!(first_result || second_result);
        assert!(boat.paddle_time_left() > 0.0);
    }

    #[test]
    fn test_paddle_reset() {
        let boat = BoatEntity::new(1, BoatVariant::Birch);
        boat.set_paddling_left(true);
        boat.tick_animation();
        boat.tick_animation();

        assert!(boat.paddle_time_left() > 0.0);

        boat.set_paddling_left(false);
        assert!((boat.paddle_time_left() - 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_collidable_flag() {
        let boat = BoatEntity::new(1, BoatVariant::Oak);
        assert!(boat.base.get_flag(EntityFlag::Collidable));
    }
}
