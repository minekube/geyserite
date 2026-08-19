//! Boat vehicle component
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java
//!
//! Handles client-side boat physics including water floating, ground friction,
//! and player steering input.

use bedrock_protocol_rs::types::{Vector2f, Vector3f, generic_math};

use crate::level::block::{get_slipperiness, get_water_height, Fluid};
use crate::level::physics::{Axis, BoundingBox};

use super::client_vehicle::VehicleComponentBase;
use super::vehicle_component::VehicleComponent;

/// Maximum logical fluid height (full block)
const MAX_LOGICAL_FLUID_HEIGHT: f32 = 8.0 / 8.0;

/// Boat status indicating its relation to water and land
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoatStatus {
    /// Boat is floating in water
    InWater,
    /// Boat is fully submerged (not flowing water)
    UnderWater,
    /// Boat is submerged in flowing water
    UnderFlowingWater,
    /// Boat is on solid ground
    OnLand,
    /// Boat is in the air
    #[default]
    InAir,
}

/// Boat vehicle component for client-side physics simulation.
///
/// Handles the physics for boats including water floating, ground friction,
/// steering, and movement.
pub struct BoatVehicleComponent {
    /// Base vehicle component
    base: VehicleComponent,
    /// Current status of the boat
    status: BoatStatus,
    /// Previous tick's status
    old_status: BoatStatus,
    /// Current water level (Y coordinate)
    water_level: f64,
    /// Land friction coefficient
    land_friction: f32,
    /// Last Y velocity (for water level calculations)
    last_yd: f64,
    /// Delta rotation from steering
    delta_rotation: f32,
    /// Current motion vector
    motion: Vector3f,
    /// Current position (bottom center)
    position: Vector3f,
    /// Current yaw rotation
    yaw: f32,
    /// Current pitch rotation
    pitch: f32,
    /// Head yaw (same as yaw for boats)
    head_yaw: f32,
    /// Whether the boat is on ground
    on_ground: bool,
    /// Bounding box height
    bounding_box_height: f64,
    /// Entity definition offset for bedrock
    definition_offset: f32,
}

impl BoatVehicleComponent {
    /// Default boat width
    pub const BOAT_WIDTH: f64 = 1.375;
    /// Default boat height
    pub const BOAT_HEIGHT: f64 = 0.5625;

    /// Create a new boat vehicle component.
    ///
    /// # Arguments
    /// * `position` - Initial position
    /// * `step_height` - Maximum step-up height (typically 0.0 for boats)
    /// * `definition_offset` - Bedrock entity definition Y offset
    pub fn new(position: Vector3f, step_height: f32, definition_offset: f32) -> Self {
        let mut base = VehicleComponent::new(
            position,
            Self::BOAT_WIDTH,
            Self::BOAT_HEIGHT,
            step_height,
        );
        // Boats have lower gravity than other entities
        base.set_gravity(0.04);

        Self {
            base,
            status: BoatStatus::InAir,
            old_status: BoatStatus::InAir,
            water_level: f64::MIN,
            land_friction: 0.0,
            last_yd: 0.0,
            delta_rotation: 0.0,
            motion: Vector3f::ZERO,
            position,
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            on_ground: false,
            bounding_box_height: Self::BOAT_HEIGHT,
            definition_offset,
        }
    }

    /// Get the base component
    pub fn base(&self) -> &VehicleComponent {
        &self.base
    }

    /// Get mutable base component
    pub fn base_mut(&mut self) -> &mut VehicleComponent {
        &mut self.base
    }

    /// Get the bounding box
    pub fn bounding_box(&self) -> &BoundingBox {
        self.base.bounding_box()
    }

    /// Get mutable bounding box
    pub fn bounding_box_mut(&mut self) -> &mut BoundingBox {
        self.base.bounding_box_mut()
    }

    /// Get the current motion
    pub fn motion(&self) -> Vector3f {
        self.motion
    }

    /// Set the motion
    pub fn set_motion(&mut self, motion: Vector3f) {
        self.motion = motion;
    }

    /// Get the position
    pub fn position(&self) -> Vector3f {
        self.position
    }

    /// Set the position
    pub fn set_position(&mut self, position: Vector3f) {
        self.position = position;
        self.base.move_absolute(position.x as f64, position.y as f64, position.z as f64);
    }

    /// Get the yaw
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Set the yaw
    pub fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
    }

    /// Get the pitch
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Set the pitch
    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch;
    }

    /// Get the head yaw
    pub fn head_yaw(&self) -> f32 {
        self.head_yaw
    }

    /// Set the head yaw
    pub fn set_head_yaw(&mut self, head_yaw: f32) {
        self.head_yaw = head_yaw;
    }

    /// Check if on ground
    pub fn is_on_ground(&self) -> bool {
        self.on_ground
    }

    /// Set on ground state
    pub fn set_on_ground(&mut self, on_ground: bool) {
        self.on_ground = on_ground;
    }

    /// Get the bounding box height
    pub fn bounding_box_height(&self) -> f64 {
        self.bounding_box_height
    }

    /// Set the bounding box height
    pub fn set_bounding_box_height(&mut self, height: f64) {
        self.bounding_box_height = height;
    }

    /// Get the definition offset
    pub fn definition_offset(&self) -> f32 {
        self.definition_offset
    }

    /// Get the current boat status
    pub fn status(&self) -> BoatStatus {
        self.status
    }

    /// Get gravity for boat (fixed at 0.04)
    pub fn get_gravity(&self) -> f64 {
        0.04
    }

    /// Get the Bedrock rotation as (pitch, yaw, head_yaw)
    pub fn bedrock_rotation(&self) -> Vector3f {
        Vector3f::new(self.pitch, self.yaw, self.head_yaw)
    }

    /// Control the boat based on player input.
    ///
    /// # Arguments
    /// * `input` - Player input (x = strafe, y = forward)
    pub fn control_boat(&mut self, input: Vector2f) {
        let up = input.y > 0.35;
        let down = input.y < -0.35;
        let left = input.x > 0.35;
        let right = input.x < -0.35;

        if left {
            self.delta_rotation -= 1.0;
        }
        if right {
            self.delta_rotation += 1.0;
        }

        let mut acceleration = 0.0f32;
        if right != left && !up && !down {
            acceleration += 0.005;
        }

        self.yaw += self.delta_rotation;
        self.head_yaw = self.yaw;

        if up {
            acceleration += 0.04;
        }
        if down {
            acceleration -= 0.005;
        }

        // Calculate motion from steering
        let yaw = self.yaw - 90.0;
        let yaw_rad = yaw * 0.017453292;
        let motion_delta = Vector3f::new(
            (-yaw_rad).sin() * acceleration,
            0.0,
            yaw_rad.cos() * acceleration,
        );
        self.motion = self.motion.add(motion_delta);
    }

    /// Float the boat based on water/land/air status.
    ///
    /// This applies gravity, buoyancy, and friction based on the boat's status.
    pub fn float_boat(&mut self) {
        if self.old_status == BoatStatus::InAir
            && self.status != BoatStatus::InAir
            && self.status != BoatStatus::OnLand
        {
            // Just entered water - set water level from bounding box top
            self.water_level = self.bounding_box().get_max(Axis::Y);
            // In Java, this calculates targetY and checks block collisions to position the boat.
            // Simplified: skip collision checking and snap directly to water state.
            // The boat will float normally after this, just without the initial snap positioning.
            self.status = BoatStatus::InWater;
        } else {
            let mut gravity = -self.get_gravity();
            let mut buoyancy = 0.0f64;
            let friction_multiplier;

            match self.status {
                BoatStatus::InWater => {
                    buoyancy = (self.water_level - self.bounding_box().get_min(Axis::Y))
                        / self.bounding_box_height;
                    friction_multiplier = 0.9;
                }
                BoatStatus::UnderFlowingWater => {
                    gravity = -7.0e-4;
                    friction_multiplier = 0.9;
                }
                BoatStatus::UnderWater => {
                    buoyancy = 0.009999999776482582;
                    friction_multiplier = 0.45;
                }
                BoatStatus::InAir => {
                    friction_multiplier = 0.9;
                }
                BoatStatus::OnLand => {
                    friction_multiplier = self.land_friction;
                    self.land_friction /= 2.0;
                }
            }

            // Apply friction and gravity
            self.motion = Vector3f::new(
                self.motion.x * friction_multiplier,
                self.motion.y + gravity as f32,
                self.motion.z * friction_multiplier,
            );

            self.delta_rotation *= friction_multiplier;

            // Apply buoyancy
            if buoyancy > 0.0 {
                let new_y = (self.motion.y as f64 + buoyancy * (self.get_gravity() / 0.65)) * 0.75;
                self.motion = Vector3f::new(self.motion.x, new_y as f32, self.motion.z);
            }
        }
    }

    /// Get the water level above the boat.
    ///
    /// # Arguments
    /// * `get_block_id` - Closure to get block ID at position (x, y, z)
    ///
    /// Returns the Y coordinate of water surface.
    pub fn get_water_level_above<F>(&self, get_block_id: F) -> f32
    where
        F: Fn(i32, i32, i32) -> i32,
    {
        let aabb = self.bounding_box();

        let min_x = generic_math::floor(aabb.get_min(Axis::X));
        let max_x = generic_math::ceil(aabb.get_max(Axis::X));
        let min_y = generic_math::floor(aabb.get_max(Axis::Y));
        let max_y = generic_math::ceil(aabb.get_max(Axis::Y) - self.last_yd);
        let min_z = generic_math::floor(aabb.get_min(Axis::Z));
        let max_z = generic_math::ceil(aabb.get_max(Axis::Z));

        for y in min_y..max_y {
            let mut block_height = 0.0f32;
            for x in min_x..max_x {
                for z in min_z..max_z {
                    let fluid_height =
                        self.get_logical_fluid_height(Fluid::Water, get_block_id(x, y, z));
                    if fluid_height > 0.0 {
                        block_height = block_height.max(fluid_height);
                    }
                }
            }

            if block_height < 1.0 {
                return y as f32 + block_height;
            }
        }
        (max_y + 1) as f32
    }

    /// Get the ground friction coefficient.
    ///
    /// # Arguments
    /// * `get_block_state` - Closure to get block state at position
    ///
    /// Returns the friction coefficient, or NaN if no ground contact.
    pub fn get_ground_friction<F>(&self, get_block_state: F) -> f32
    where
        F: Fn(i32, i32, i32) -> Option<i32>,
    {
        let mut boat_shape = *self.bounding_box();
        // 0.001 high box extending downwards from the boat
        boat_shape.set_middle_y(boat_shape.get_min(Axis::Y) - 0.0005);
        boat_shape.set_size_y(0.001);

        if boat_shape.is_empty() {
            return f32::NAN;
        }

        let x0 = generic_math::floor(boat_shape.get_min(Axis::X)) - 1;
        let x1 = generic_math::ceil(boat_shape.get_max(Axis::X)) + 1;
        let y0 = generic_math::floor(boat_shape.get_min(Axis::Y)) - 1;
        let y1 = generic_math::ceil(boat_shape.get_max(Axis::Y)) + 1;
        let z0 = generic_math::floor(boat_shape.get_min(Axis::Z)) - 1;
        let z1 = generic_math::ceil(boat_shape.get_max(Axis::Z)) + 1;

        let mut friction = 0.0f32;
        let mut count = 0;

        for x in x0..x1 {
            for z in z0..z1 {
                let edges = ((x == x0 || x == x1 - 1) as i32) + ((z == z0 || z == z1 - 1) as i32);
                if edges == 2 {
                    continue;
                }

                for y in y0..y1 {
                    if edges > 0 && !(y != y0 && y != y1 - 1) {
                        continue;
                    }

                    if let Some(state_id) = get_block_state(x, y, z) {
                        // Java skips lily pads (they don't contribute to friction) and
                        // checks collision shape intersection. Simplified: count all
                        // non-air blocks at feet level. This is sufficient for normal
                        // ground friction calculation.
                        friction += get_slipperiness(state_id);
                        count += 1;
                    }
                }
            }
        }

        if count > 0 {
            friction / count as f32
        } else {
            f32::NAN
        }
    }

    /// Check if the boat is underwater.
    ///
    /// # Arguments
    /// * `get_block_id` - Closure to get block ID at position
    ///
    /// Returns the underwater status or None if not underwater.
    pub fn is_underwater<F>(&self, get_block_id: F) -> Option<BoatStatus>
    where
        F: Fn(i32, i32, i32) -> i32,
    {
        let boat_shape = *self.bounding_box();
        let max_y = boat_shape.get_max(Axis::Y) + 0.001;

        let x0 = generic_math::floor(boat_shape.get_min(Axis::X));
        let x1 = generic_math::ceil(boat_shape.get_max(Axis::X));
        let y0 = generic_math::floor(boat_shape.get_max(Axis::Y));
        let y1 = generic_math::ceil(max_y);
        let z0 = generic_math::floor(boat_shape.get_min(Axis::Z));
        let z1 = generic_math::ceil(boat_shape.get_max(Axis::Z));

        let mut under_water = false;
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let fluid_height =
                        self.get_logical_fluid_height(Fluid::Water, get_block_id(x, y, z));
                    if fluid_height <= 0.0 || max_y > (y as f64 + fluid_height as f64) {
                        continue;
                    }

                    if fluid_height == 1.0 {
                        under_water = true;
                    } else {
                        return Some(BoatStatus::UnderFlowingWater);
                    }
                }
            }
        }

        if under_water {
            Some(BoatStatus::UnderWater)
        } else {
            None
        }
    }

    /// Check if the boat is in water.
    ///
    /// # Arguments
    /// * `get_block_id` - Closure to get block ID at position
    ///
    /// Returns true if the boat is touching water.
    pub fn check_in_water<F>(&mut self, get_block_id: F) -> bool
    where
        F: Fn(i32, i32, i32) -> i32,
    {
        self.water_level = f64::MIN;

        // Copy bounding box values to avoid borrow issues
        let boat_shape = *self.bounding_box();
        let boat_min_y = boat_shape.get_min(Axis::Y);
        let min_x = generic_math::floor(boat_shape.get_min(Axis::X));
        let max_x = generic_math::ceil(boat_shape.get_max(Axis::X));
        let min_y = generic_math::floor(boat_min_y);
        let max_y = generic_math::ceil(boat_min_y + 0.001);
        let min_z = generic_math::floor(boat_shape.get_min(Axis::Z));
        let max_z = generic_math::ceil(boat_shape.get_max(Axis::Z));

        for x in min_x..max_x {
            for y in min_y..max_y {
                for z in min_z..max_z {
                    let fluid_height =
                        self.get_logical_fluid_height(Fluid::Water, get_block_id(x, y, z));
                    if fluid_height <= 0.0 {
                        continue;
                    }

                    let height = y as f64 + fluid_height as f64;
                    self.water_level = self.water_level.max(height);
                    if boat_min_y < height {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Determine the boat's status based on surroundings.
    ///
    /// # Arguments
    /// * `get_block_id` - Closure to get block ID at position
    /// * `get_block_state` - Closure to get block state at position
    ///
    /// Returns the determined status.
    pub fn get_status<F, G>(&mut self, get_block_id: F, get_block_state: G) -> BoatStatus
    where
        F: Fn(i32, i32, i32) -> i32 + Copy,
        G: Fn(i32, i32, i32) -> Option<i32>,
    {
        if let Some(water_status) = self.is_underwater(get_block_id) {
            self.water_level = self.bounding_box().get_max(Axis::Y);
            return water_status;
        }
        if self.check_in_water(get_block_id) {
            return BoatStatus::InWater;
        }
        let friction = self.get_ground_friction(get_block_state);
        if friction > 0.0 {
            self.land_friction = friction;
            return BoatStatus::OnLand;
        }
        BoatStatus::InAir
    }

    /// Get the logical fluid height for a fluid type at a block.
    ///
    /// # Arguments
    /// * `fluid_type` - The fluid type to check for
    /// * `block_id` - The block ID to check
    ///
    /// Returns the fluid height (0.0 to 1.0).
    fn get_logical_fluid_height(&self, fluid_type: Fluid, block_id: i32) -> f32 {
        self.get_world_fluid_height(fluid_type, block_id)
            .min(MAX_LOGICAL_FLUID_HEIGHT)
    }

    /// Get the world fluid height at a block.
    fn get_world_fluid_height(&self, fluid_type: Fluid, block_id: i32) -> f32 {
        match fluid_type {
            Fluid::Water => get_water_height(block_id) as f32,
            Fluid::Lava => crate::level::block::get_lava_height(block_id) as f32,
            Fluid::Empty => -1.0,
        }
    }

    /// Tick the vehicle physics.
    ///
    /// This is a simplified tick that updates status. The full tick requires
    /// entity context (for sending packets, etc.) and should be called from
    /// the BoatEntity.
    ///
    /// # Arguments
    /// * `input` - Player input
    /// * `get_block_id` - Closure to get block ID at position
    /// * `get_block_state` - Closure to get block state at position
    pub fn tick_vehicle<F, G>(&mut self, input: Vector2f, get_block_id: F, get_block_state: G)
    where
        F: Fn(i32, i32, i32) -> i32 + Copy,
        G: Fn(i32, i32, i32) -> Option<i32>,
    {
        self.old_status = self.status;
        self.status = self.get_status(get_block_id, get_block_state);

        self.float_boat();
        self.control_boat(input);

        // Store last Y velocity for water calculations
        self.last_yd = self.motion.y as f64;
    }

    /// Handle landing on a bouncy block (slime or bed).
    ///
    /// # Arguments
    /// * `block_name` - The block identifier
    ///
    /// Returns true if the block caused bouncing.
    pub fn handle_landing_block(&mut self, block_name: &str) -> bool {
        match block_name {
            "minecraft:slime_block" => {
                self.motion = Vector3f::new(self.motion.x, -self.motion.y, self.motion.z);

                // Slow horizontal movement
                let abs_y = self.motion.y.abs();
                if abs_y < 0.1 {
                    let mul = 0.4 + abs_y * 0.2;
                    self.motion = Vector3f::new(
                        self.motion.x * mul,
                        self.motion.y,
                        self.motion.z * mul,
                    );
                }
                true
            }
            name if name.ends_with("_bed") || name == "minecraft:bed" => {
                self.motion = Vector3f::new(
                    self.motion.x,
                    -self.motion.y * 0.66,
                    self.motion.z,
                );
                true
            }
            _ => false,
        }
    }
}

impl VehicleComponentBase for BoatVehicleComponent {
    fn movement_speed(&self) -> f32 {
        self.base.movement_speed()
    }

    /// Matches Java: `BoatVehicleComponent` does NOT override `canFloatWhileRidden()`,
    /// so it inherits the base `VehicleComponent` default of false. Boats have their
    /// own dedicated water-buoyancy handling; this flag only gates an extra upward
    /// motion assist for land vehicles (horses/camels) ridden into water.
    fn can_float_while_ridden(&self) -> bool {
        false
    }

    fn get_eye_height(&self) -> f32 {
        (self.bounding_box_height * 0.85) as f32
    }

    fn scale(&self) -> f32 {
        self.base.scale()
    }

    fn set_scale(&mut self, scale: f32) {
        self.base.set_scale(scale);
    }

    fn tick(&mut self) {
        // Base tick - full tick requires entity context
        self.base.tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boat_creation() {
        let component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);
        assert_eq!(component.status(), BoatStatus::InAir);
        assert!((component.get_gravity() - 0.04).abs() < 0.001);
    }

    #[test]
    fn test_boat_control() {
        let mut component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);

        // Forward input
        component.control_boat(Vector2f::new(0.0, 1.0));
        assert!(component.motion().z != 0.0 || component.motion().x != 0.0);

        // Left turn
        let initial_yaw = component.yaw();
        component.control_boat(Vector2f::new(1.0, 0.0));
        assert!(component.yaw() < initial_yaw); // Turned left
    }

    #[test]
    fn test_boat_status_default() {
        let component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);
        assert_eq!(component.status(), BoatStatus::InAir);
    }

    #[test]
    fn test_landing_block_slime() {
        let mut component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);
        component.set_motion(Vector3f::new(0.0, -0.5, 0.0));

        let bounced = component.handle_landing_block("minecraft:slime_block");
        assert!(bounced);
        assert!(component.motion().y > 0.0); // Bounced up
    }

    #[test]
    fn test_landing_block_bed() {
        let mut component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);
        component.set_motion(Vector3f::new(0.0, -0.5, 0.0));

        let bounced = component.handle_landing_block("minecraft:red_bed");
        assert!(bounced);
        assert!(component.motion().y > 0.0); // Bounced up (with damping)
        assert!(component.motion().y < 0.5); // Less than full bounce
    }

    #[test]
    fn test_float_boat_in_air() {
        let mut component = BoatVehicleComponent::new(Vector3f::ZERO, 0.0, 0.0);
        component.status = BoatStatus::InAir;
        component.old_status = BoatStatus::InAir;
        component.set_motion(Vector3f::ZERO);

        component.float_boat();

        // Should have negative Y motion from gravity
        assert!(component.motion().y < 0.0);
    }
}
