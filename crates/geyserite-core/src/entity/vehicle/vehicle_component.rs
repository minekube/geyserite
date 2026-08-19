//! Vehicle component for client-side vehicle physics
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//!
//! This component handles the physics simulation for vehicles that can be
//! controlled by the Bedrock client, including movement, collision, and
//! fluid interactions.

use bedrock_protocol_rs::types::Vector3f;

use crate::level::block::Fluid;
use crate::level::physics::BoundingBox;
use crate::util::math::{clamp_f32, clamp_f64};
use geyserite_protocol_java::data::{AttributeType, Effect};

use super::client_vehicle::VehicleComponentBase;

// Constants for vehicle physics
// Note: MAX_LOGICAL_FLUID_HEIGHT is also defined in boat_vehicle_component.rs
// for use in that module. This is the canonical definition for the base component.
#[allow(dead_code)]
const MAX_LOGICAL_FLUID_HEIGHT: f32 = 8.0 / 8.0; // 8 fluid levels (1.0)
const BASE_SLIPPERINESS_CUBED: f32 = 0.6 * 0.6 * 0.6;
const MIN_VELOCITY: f32 = 0.003;

/// A pair of fluid type and height
#[derive(Debug, Clone, Copy)]
pub struct FluidHeightPair {
    pub fluid: Fluid,
    pub height: f64,
}

impl FluidHeightPair {
    pub fn empty() -> Self {
        Self {
            fluid: Fluid::Empty,
            height: 0.0,
        }
    }

    pub fn new(fluid: Fluid, height: f64) -> Self {
        Self { fluid, height }
    }
}

/// Vehicle component that handles physics simulation for client-controlled vehicles.
///
/// This is a generic component that can be attached to any entity that implements
/// the ClientVehicle trait.
pub struct VehicleComponent {
    /// The bounding box for collision detection
    bounding_box: BoundingBox,
    /// Whether the vehicle is currently in water
    in_water: bool,
    /// Step height for stepping up blocks
    step_height: f32,
    /// Movement speed attribute
    move_speed: f32,
    /// Gravity attribute
    gravity: f64,
    /// Water movement efficiency
    water_movement_efficiency: f64,
    /// Land movement efficiency
    movement_efficiency: f64,
    /// Levitation effect level (0 = no effect, >0 = amplifier + 1)
    effect_levitation: i32,
    /// Whether slow falling effect is active
    effect_slow_falling: bool,
    /// Whether weaving effect is active (for cobweb)
    effect_weaving: bool,
    /// Current scale factor
    scale: f32,
}

impl VehicleComponent {
    /// Create a new vehicle component with the given step height.
    ///
    /// # Arguments
    /// * `position` - Initial position (x, y, z)
    /// * `width` - Entity width for bounding box
    /// * `height` - Entity height for bounding box
    /// * `step_height` - Maximum step-up height
    pub fn new(position: Vector3f, width: f64, height: f64, step_height: f32) -> Self {
        let bounding_box = BoundingBox::new(
            position.x as f64,
            position.y as f64 + height / 2.0,
            position.z as f64,
            width,
            height,
            width,
        );

        Self {
            bounding_box,
            in_water: false,
            step_height,
            move_speed: AttributeType::MovementSpeed.default_value() as f32,
            gravity: AttributeType::Gravity.default_value(),
            water_movement_efficiency: AttributeType::WaterMovementEfficiency.default_value(),
            movement_efficiency: AttributeType::MovementEfficiency.default_value(),
            effect_levitation: 0,
            effect_slow_falling: false,
            effect_weaving: false,
            scale: 1.0,
        }
    }

    /// Get the bounding box
    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    /// Get mutable bounding box
    pub fn bounding_box_mut(&mut self) -> &mut BoundingBox {
        &mut self.bounding_box
    }

    /// Check if the vehicle is in water
    pub fn is_in_water(&self) -> bool {
        self.in_water
    }

    /// Set the width of the bounding box
    pub fn set_width(&mut self, width: f32) {
        self.bounding_box.set_size_x(width as f64);
        self.bounding_box.set_size_z(width as f64);
    }

    /// Set the height of the bounding box
    pub fn set_height(&mut self, height: f32) {
        let old_height = self.bounding_box.size_y();
        let delta = (height as f64 - old_height) / 2.0;
        self.bounding_box.translate(0.0, delta, 0.0);
        self.bounding_box.set_size_y(height as f64);
    }

    /// Move to an absolute position
    pub fn move_absolute(&mut self, x: f64, y: f64, z: f64) {
        self.bounding_box.set_middle_x(x);
        self.bounding_box.set_middle_y(y + self.bounding_box.size_y() / 2.0);
        self.bounding_box.set_middle_z(z);
    }

    /// Move to an absolute position from a vector
    pub fn move_absolute_vec(&mut self, pos: (f64, f64, f64)) {
        self.move_absolute(pos.0, pos.1, pos.2);
    }

    /// Move relative to current position
    pub fn move_relative(&mut self, dx: f64, dy: f64, dz: f64) {
        self.bounding_box.translate(dx, dy, dz);
    }

    /// Set an effect on the vehicle
    pub fn set_effect(&mut self, effect: Effect, amplifier: i32) {
        match effect {
            Effect::Levitation => self.effect_levitation = amplifier + 1,
            Effect::SlowFalling => self.effect_slow_falling = true,
            Effect::Weaving => self.effect_weaving = true,
            _ => {}
        }
    }

    /// Remove an effect from the vehicle
    pub fn remove_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Levitation => self.effect_levitation = 0,
            Effect::SlowFalling => self.effect_slow_falling = false,
            Effect::Weaving => self.effect_weaving = false,
            _ => {}
        }
    }

    /// Set the step height (clamped to 1.0..10.0)
    pub fn set_step_height(&mut self, step_height: f32) {
        self.step_height = clamp_f32(step_height, 1.0, 10.0);
    }

    /// Get the step height
    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    /// Set gravity (clamped to -1.0..1.0)
    pub fn set_gravity(&mut self, gravity: f64) {
        self.gravity = clamp_f64(gravity, -1.0, 1.0);
    }

    /// Get the current gravity
    pub fn get_gravity(&self, has_gravity: bool, motion_y: f32) -> f64 {
        if !has_gravity {
            return 0.0;
        }

        if motion_y <= 0.0 && self.effect_slow_falling {
            return self.gravity.min(0.01);
        }

        self.gravity
    }

    /// Get the move speed
    pub fn move_speed(&self) -> f32 {
        self.move_speed
    }

    /// Set the move speed
    pub fn set_move_speed(&mut self, speed: f32) {
        self.move_speed = speed;
    }

    /// Get water movement efficiency
    pub fn water_movement_efficiency(&self) -> f64 {
        self.water_movement_efficiency
    }

    /// Set water movement efficiency
    pub fn set_water_movement_efficiency(&mut self, efficiency: f64) {
        self.water_movement_efficiency = efficiency;
    }

    /// Get movement efficiency
    pub fn movement_efficiency(&self) -> f64 {
        self.movement_efficiency
    }

    /// Set movement efficiency
    pub fn set_movement_efficiency(&mut self, efficiency: f64) {
        self.movement_efficiency = efficiency;
    }

    /// Normalize a vector, returning zero vector if length is very small.
    /// Java edition uses this to avoid NaN from dividing by zero.
    pub fn java_normalize(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
        let len_sq = x * x + y * y + z * z;
        if len_sq < 1.0e-10 {
            return (0.0, 0.0, 0.0);
        }
        let len = len_sq.sqrt();
        (x / len, y / len, z / len)
    }

    /// Get the input vector transformed by vehicle rotation
    ///
    /// # Arguments
    /// * `speed` - Movement speed multiplier
    /// * `input` - Raw input vector (strafe, 0, forward)
    /// * `yaw` - Vehicle yaw in degrees
    pub fn get_input_vector(speed: f32, input: Vector3f, yaw: f32) -> Vector3f {
        let len_sq = input.length_squared();
        if len_sq < 1.0e-7 {
            return Vector3f::ZERO;
        }

        let mut input = input;
        if len_sq > 1.0 {
            input = input.normalized();
        }
        input = input * speed;

        // Rotate by yaw
        let yaw_rad = yaw.to_radians();
        let sin = yaw_rad.sin();
        let cos = yaw_rad.cos();

        Vector3f::new(
            input.x * cos - input.z * sin,
            input.y,
            input.z * cos + input.x * sin,
        )
    }

    /// Get the water slow down factor
    pub fn get_water_slow_down() -> f32 {
        0.8
    }

    /// Get fluid gravity adjustment for swimming
    pub fn get_fluid_gravity(motion: Vector3f, gravity: f64, is_sprinting: bool, falling: bool) -> Vector3f {
        if gravity != 0.0 && !is_sprinting {
            let new_y = (motion.y as f64 - gravity / 16.0) as f32;
            let new_y = if falling && (motion.y - 0.005).abs() >= MIN_VELOCITY && new_y.abs() < MIN_VELOCITY {
                -MIN_VELOCITY
            } else {
                new_y
            };
            Vector3f::new(motion.x, new_y, motion.z)
        } else {
            motion
        }
    }

    /// Get the block movement multiplier for special blocks (cobweb, powder snow, berry bush)
    ///
    /// Returns None if no multiplier should be applied
    pub fn get_block_movement_multiplier_for_block(block_name: &str, has_weaving: bool) -> Option<Vector3f> {
        match block_name {
            "minecraft:cobweb" => {
                if has_weaving {
                    Some(Vector3f::new(0.5, 0.25, 0.5))
                } else {
                    Some(Vector3f::new(0.25, 0.05, 0.25))
                }
            }
            "minecraft:powder_snow" => Some(Vector3f::new(0.9, 1.5, 0.9)),
            "minecraft:sweet_berry_bush" => Some(Vector3f::new(0.8, 0.75, 0.8)),
            _ => None,
        }
    }

    /// Get the velocity multiplier for soul sand/honey blocks
    pub fn get_velocity_multiplier_for_block(block_name: &str) -> f32 {
        match block_name {
            "minecraft:soul_sand" | "minecraft:honey_block" => 0.4,
            _ => 1.0,
        }
    }

    /// Get the jump velocity multiplier for honey blocks
    pub fn get_jump_velocity_multiplier_for_block(block_name: &str) -> f32 {
        match block_name {
            "minecraft:honey_block" => 0.5,
            _ => 1.0,
        }
    }

    /// Handle honey block collision (sliding down)
    pub fn on_honey_block_collision(on_ground: bool, motion: Vector3f) -> Vector3f {
        if on_ground || motion.y >= -0.08 {
            return motion;
        }

        let mul = if motion.y < -0.13 {
            -0.05 / motion.y
        } else {
            1.0
        };

        Vector3f::new(motion.x * mul, -0.05, motion.z * mul)
    }

    /// Handle bubble column collision
    pub fn on_bubble_column_collision(motion: Vector3f, drag: bool) -> Vector3f {
        let new_y = if drag {
            (motion.y - 0.03).max(-0.3)
        } else {
            (motion.y + 0.06).min(0.7)
        };

        Vector3f::new(motion.x, new_y, motion.z)
    }

    /// Calculate land movement drag
    pub fn calculate_land_drag(on_ground: bool, slipperiness: f32) -> f32 {
        if on_ground {
            0.91 * slipperiness
        } else {
            0.91
        }
    }

    /// Calculate land movement speed
    pub fn calculate_land_speed(vehicle_speed: f32, on_ground: bool, slipperiness: f32) -> f32 {
        if on_ground {
            vehicle_speed * (BASE_SLIPPERINESS_CUBED / (slipperiness * slipperiness * slipperiness))
        } else {
            0.1
        }
    }
}

impl VehicleComponentBase for VehicleComponent {
    fn movement_speed(&self) -> f32 {
        self.move_speed
    }

    /// Matches Java: base `VehicleComponent.canFloatWhileRidden()` returns false;
    /// specific vehicles (horse, boat, camel) override this to true.
    fn can_float_while_ridden(&self) -> bool {
        false
    }

    fn get_eye_height(&self) -> f32 {
        (self.bounding_box.size_y() * 0.85) as f32
    }

    fn scale(&self) -> f32 {
        self.scale
    }

    fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    fn tick(&mut self) {
        // Base implementation does nothing
        // Subclasses override for specific behavior
    }
}

/// Context for vehicle physics calculations.
///
/// Caches block data for efficient access during physics simulation.
pub struct VehicleContext {
    /// Center position of the vehicle
    center_pos: (f64, f64, f64),
    /// Cached center position for block cache validation
    cache_pos: Option<(f64, f64, f64)>,
    /// Supporting block position (for slipperiness calculations)
    supporting_block_pos: Option<(i32, i32, i32)>,
}

impl VehicleContext {
    /// Create a new vehicle context
    pub fn new() -> Self {
        Self {
            center_pos: (0.0, 0.0, 0.0),
            cache_pos: None,
            supporting_block_pos: None,
        }
    }

    /// Load surrounding blocks for the vehicle's current position
    pub fn load_surrounding_blocks(&mut self, bounding_box: &BoundingBox) {
        self.center_pos = bounding_box.get_bottom_center();

        // Check if we need to reload the cache
        if let Some(cached) = self.cache_pos {
            let dx = cached.0 - self.center_pos.0;
            let dy = cached.1 - self.center_pos.1;
            let dz = cached.2 - self.center_pos.2;
            if dx * dx + dy * dy + dz * dz <= 1.0 {
                // Cache is still valid
                return;
            }
        }

        // Block loading is handled by the vehicle entity when it provides block IDs
        // through callbacks. The VehicleContext is used as a cache for collision data.
        // See Java's VehicleContext.loadSurroundingBlocks() for reference.
        self.cache_pos = Some(self.center_pos);
        self.supporting_block_pos = None;
    }

    /// Get the center position
    pub fn center_pos(&self) -> (f64, f64, f64) {
        self.center_pos
    }

    /// Get the supporting block position
    pub fn supporting_block_pos(&self) -> Option<(i32, i32, i32)> {
        self.supporting_block_pos
    }

    /// Set the supporting block position
    pub fn set_supporting_block_pos(&mut self, pos: Option<(i32, i32, i32)>) {
        self.supporting_block_pos = pos;
    }
}

impl Default for VehicleContext {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vehicle_component_creation() {
        let component = VehicleComponent::new(Vector3f::new(0.0, 0.0, 0.0), 0.6, 1.8, 0.6);
        assert_eq!(component.step_height(), 0.6);
        assert!(!component.is_in_water());
    }

    #[test]
    fn test_effect_handling() {
        let mut component = VehicleComponent::new(Vector3f::ZERO, 1.0, 1.0, 0.5);

        component.set_effect(Effect::Levitation, 2);
        assert_eq!(component.effect_levitation, 3);

        component.remove_effect(Effect::Levitation);
        assert_eq!(component.effect_levitation, 0);
    }

    #[test]
    fn test_java_normalize() {
        let (x, y, z) = VehicleComponent::java_normalize(3.0, 0.0, 4.0);
        assert!((x - 0.6).abs() < 0.001);
        assert!(y.abs() < 0.001);
        assert!((z - 0.8).abs() < 0.001);

        // Very small vector should return zero
        let (x, y, z) = VehicleComponent::java_normalize(1e-6, 0.0, 0.0);
        assert_eq!((x, y, z), (0.0, 0.0, 0.0));
    }

    #[test]
    fn test_input_vector() {
        // Forward input with no rotation
        let input = VehicleComponent::get_input_vector(1.0, Vector3f::new(0.0, 0.0, 1.0), 0.0);
        assert!((input.z - 1.0).abs() < 0.001);

        // Forward input with 90 degree rotation
        let input = VehicleComponent::get_input_vector(1.0, Vector3f::new(0.0, 0.0, 1.0), 90.0);
        assert!((input.x - (-1.0)).abs() < 0.001);
    }

    #[test]
    fn test_honey_block_collision() {
        // On ground, no change
        let motion = Vector3f::new(1.0, -0.1, 1.0);
        let result = VehicleComponent::on_honey_block_collision(true, motion);
        assert_eq!(result, motion);

        // Falling fast, should slow down
        let motion = Vector3f::new(1.0, -0.2, 1.0);
        let result = VehicleComponent::on_honey_block_collision(false, motion);
        assert_eq!(result.y, -0.05);
    }
}
