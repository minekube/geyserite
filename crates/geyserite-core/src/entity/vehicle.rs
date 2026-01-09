//! Vehicle entity system
//!
//! Ported from:
//! - org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! - org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java
//! - org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/vehicle
//!
//! Client-side vehicle movement prediction for boats, horses, etc.

/// Trait for entities that can be ridden as vehicles
///
/// Ported from: ClientVehicle.java
pub trait ClientVehicle {
    /// Get the vehicle component for this entity
    fn vehicle_component(&self) -> &dyn VehicleComponentTrait;

    /// Get ridden input vector from player input
    ///
    /// MojMap: LivingEntity#getRiddenInput
    fn get_ridden_input(&self, input_x: f32, input_y: f32) -> (f32, f32, f32);

    /// Get vehicle speed
    ///
    /// MojMap: LivingEntity#getRiddenSpeed
    fn get_vehicle_speed(&self) -> f32;

    /// Check if this vehicle is controlled by the client
    ///
    /// MojMap: Mob#getControllingPassenger
    fn is_client_controlled(&self) -> bool;

    /// Whether this vehicle can walk on lava (e.g., strider)
    fn can_walk_on_lava(&self) -> bool {
        false
    }

    /// Whether this vehicle can climb (most can)
    fn can_climb(&self) -> bool {
        true
    }
}

/// Trait for vehicle components
pub trait VehicleComponentTrait: Send + Sync {
    /// Tick the vehicle physics
    fn tick_vehicle(&mut self);

    /// Get current position
    fn position(&self) -> (f64, f64, f64);

    /// Get current motion
    fn motion(&self) -> (f32, f32, f32);

    /// Set motion
    fn set_motion(&mut self, x: f32, y: f32, z: f32);

    /// Check if on ground
    fn is_on_ground(&self) -> bool;

    /// Get gravity
    fn gravity(&self) -> f64;
}

/// Boat status for physics simulation
///
/// Ported from: BoatVehicleComponent.Status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoatStatus {
    /// In water (floating)
    InWater,
    /// Under water (submerged)
    UnderWater,
    /// Under flowing water
    UnderFlowingWater,
    /// On land (friction)
    OnLand,
    /// In air (falling)
    #[default]
    InAir,
}

/// Boat vehicle component for client-side prediction
///
/// Ported from: BoatVehicleComponent.java
#[derive(Debug, Clone)]
pub struct BoatVehicleComponent {
    /// Current status
    pub status: BoatStatus,
    /// Previous status
    pub old_status: BoatStatus,
    /// Water level Y coordinate
    pub water_level: f64,
    /// Land friction coefficient
    pub land_friction: f32,
    /// Last Y delta
    pub last_yd: f64,
    /// Delta rotation for steering
    pub delta_rotation: f32,
    /// Gravity (0.04 for boats)
    pub gravity: f64,
    /// Step height
    pub step_height: f32,
    /// Current position
    position: (f64, f64, f64),
    /// Current motion
    motion: (f32, f32, f32),
    /// On ground flag
    on_ground: bool,
}

impl BoatVehicleComponent {
    /// Boat gravity constant
    pub const BOAT_GRAVITY: f64 = 0.04;

    /// Create a new boat vehicle component
    pub fn new(step_height: f32) -> Self {
        Self {
            status: BoatStatus::InAir,
            old_status: BoatStatus::InAir,
            water_level: f64::MIN,
            land_friction: 0.0,
            last_yd: 0.0,
            delta_rotation: 0.0,
            gravity: Self::BOAT_GRAVITY,
            step_height,
            position: (0.0, 0.0, 0.0),
            motion: (0.0, 0.0, 0.0),
            on_ground: false,
        }
    }

    /// Set position
    pub fn set_position(&mut self, x: f64, y: f64, z: f64) {
        self.position = (x, y, z);
    }

    /// Set on ground
    pub fn set_on_ground(&mut self, on_ground: bool) {
        self.on_ground = on_ground;
    }

    /// Get friction multiplier based on status
    pub fn get_friction_multiplier(&self) -> f32 {
        match self.status {
            BoatStatus::InWater => 0.9,
            BoatStatus::UnderFlowingWater => 0.9,
            BoatStatus::UnderWater => 0.45,
            BoatStatus::InAir => 0.9,
            BoatStatus::OnLand => self.land_friction,
        }
    }

    /// Get gravity based on status
    pub fn get_effective_gravity(&self) -> f64 {
        match self.status {
            BoatStatus::UnderFlowingWater => -7.0e-4,
            _ => -self.gravity,
        }
    }

    /// Get buoyancy based on status and water level
    pub fn get_buoyancy(&self, bounding_box_min_y: f64, bounding_box_height: f64) -> f64 {
        match self.status {
            BoatStatus::InWater => {
                (self.water_level - bounding_box_min_y) / bounding_box_height
            }
            BoatStatus::UnderWater => 0.009999999776482582,
            _ => 0.0,
        }
    }
}

impl VehicleComponentTrait for BoatVehicleComponent {
    fn tick_vehicle(&mut self) {
        // Simplified tick - actual implementation would process physics
        self.old_status = self.status;
    }

    fn position(&self) -> (f64, f64, f64) {
        self.position
    }

    fn motion(&self) -> (f32, f32, f32) {
        self.motion
    }

    fn set_motion(&mut self, x: f32, y: f32, z: f32) {
        self.motion = (x, y, z);
    }

    fn is_on_ground(&self) -> bool {
        self.on_ground
    }

    fn gravity(&self) -> f64 {
        self.gravity
    }
}

/// Wind charge entity type
///
/// Ported from: AbstractWindChargeEntity.java
#[derive(Debug, Clone)]
pub struct WindChargeEntity {
    /// Entity ID
    pub entity_id: i64,
}

impl WindChargeEntity {
    /// Create a new wind charge entity
    pub fn new(entity_id: i64) -> Self {
        Self { entity_id }
    }

    /// Wind charge drag - always 1.0 (no drag)
    pub fn get_drag(&self) -> f32 {
        1.0
    }
}

/// Boostable vehicle component
///
/// Ported from: org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java
///
/// Used for vehicles that can be boosted (pigs with carrot on a stick, striders)
#[derive(Debug, Clone)]
pub struct BoostableVehicleComponent {
    /// Current boost length in ticks
    boost_length: i32,
    /// Current boost tick counter
    boost_ticks: i32,
    /// Step height for this vehicle
    pub step_height: f32,
}

impl BoostableVehicleComponent {
    /// Create a new boostable vehicle component
    pub fn new(step_height: f32) -> Self {
        Self {
            boost_length: 0,
            boost_ticks: 1,
            step_height,
        }
    }

    /// Start a boost with the given duration
    pub fn start_boost(&mut self, boost_length: i32) {
        self.boost_length = boost_length;
        self.boost_ticks = 1;
    }

    /// Get the current boost multiplier
    ///
    /// Returns 1.0 when not boosting, up to ~2.15 at peak boost
    pub fn get_boost_multiplier(&self) -> f32 {
        if self.is_boosting() {
            // sin wave boost: 1.0 + 1.15 * sin(progress * PI)
            let progress = self.boost_ticks as f32 / self.boost_length as f32;
            1.0 + 1.15 * (progress * std::f32::consts::PI).sin()
        } else {
            1.0
        }
    }

    /// Check if currently boosting
    pub fn is_boosting(&self) -> bool {
        self.boost_ticks <= self.boost_length && self.boost_length > 0
    }

    /// Tick the boost timer
    pub fn tick_boost(&mut self) {
        if self.is_boosting() {
            self.boost_ticks += 1;
        }
    }

    /// Get remaining boost ticks
    pub fn remaining_boost_ticks(&self) -> i32 {
        if self.is_boosting() {
            self.boost_length - self.boost_ticks
        } else {
            0
        }
    }

    /// Reset boost
    pub fn reset_boost(&mut self) {
        self.boost_length = 0;
        self.boost_ticks = 1;
    }
}

/// Camel vehicle component
///
/// Ported from: org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java
///
/// Handles camel-specific movement including sitting, standing, and dashing.
#[derive(Debug, Clone)]
pub struct CamelVehicleComponent {
    /// Step height for camel (1.5 blocks)
    pub step_height: f32,
    /// Horse jump strength
    pub horse_jump_strength: f32,
    /// Last pose change tick (negative = sitting)
    pub last_pose_tick: i64,
    /// Dash cooldown tick
    dash_tick: i32,
    /// Jump boost effect level
    effect_jump_boost: i32,
}

impl CamelVehicleComponent {
    /// Ticks to stand up from sitting
    pub const STANDING_TICKS: i32 = 52;
    /// Dash cooldown duration
    pub const DASH_TICKS: i32 = 55;
    /// Default step height
    pub const DEFAULT_STEP_HEIGHT: f32 = 1.5;

    /// Create a new camel vehicle component
    pub fn new() -> Self {
        Self {
            step_height: Self::DEFAULT_STEP_HEIGHT,
            horse_jump_strength: 0.42,
            last_pose_tick: 0,
            dash_tick: 0,
            effect_jump_boost: 0,
        }
    }

    /// Set horse jump strength
    pub fn set_horse_jump_strength(&mut self, strength: f32) {
        self.horse_jump_strength = strength;
    }

    /// Set last pose tick
    pub fn set_last_pose_tick(&mut self, tick: i64) {
        self.last_pose_tick = tick;
    }

    /// Start dash cooldown
    pub fn start_dash_cooldown(&mut self, current_tick: i32) {
        self.dash_tick = current_tick + Self::DASH_TICKS;
    }

    /// Check if in dash cooldown
    pub fn is_dash_cooldown(&self, current_tick: i32) -> bool {
        self.dash_tick != 0 && current_tick <= self.dash_tick
    }

    /// Update dash cooldown state
    pub fn tick_dash(&mut self, current_tick: i32) -> bool {
        if self.dash_tick != 0 {
            if current_tick > self.dash_tick {
                self.dash_tick = 0;
                return false; // Cooldown ended
            }
            return true; // Still in cooldown
        }
        false
    }

    /// Check if camel is stationary (sitting or standing up)
    pub fn is_stationary(&self, world_ticks: i64) -> bool {
        self.last_pose_tick < 0 || world_ticks < self.last_pose_tick + Self::STANDING_TICKS as i64
    }

    /// Set jump boost effect
    pub fn set_jump_boost(&mut self, amplifier: i32) {
        self.effect_jump_boost = amplifier + 1;
    }

    /// Remove jump boost effect
    pub fn remove_jump_boost(&mut self) {
        self.effect_jump_boost = 0;
    }

    /// Get jump boost level
    pub fn jump_boost(&self) -> i32 {
        self.effect_jump_boost
    }

    /// Calculate dash input velocity
    ///
    /// Returns (horizontal_multiplier, vertical_component) for dash
    pub fn calculate_dash_velocity(
        &self,
        jump_strength: f32,
        move_speed: f32,
        velocity_multiplier: f32,
        jump_velocity_multiplier: f32,
    ) -> Option<(f32, f32)> {
        if jump_strength <= 0.0 {
            return None;
        }

        // Normalize jump strength (90+ = 100%)
        let normalized_strength = if jump_strength >= 90.0 {
            1.0
        } else {
            0.4 + 0.4 * jump_strength / 90.0
        };

        // Horizontal: 22.2222 * strength * moveSpeed * velocityMultiplier
        let horizontal = 22.2222 * normalized_strength * move_speed * velocity_multiplier;

        // Vertical: 1.4285 * strength * (jumpStrength * jumpVelocityMultiplier + effectBoost * 0.1)
        let vertical = 1.4285
            * normalized_strength
            * (self.horse_jump_strength * jump_velocity_multiplier + self.effect_jump_boost as f32 * 0.1);

        Some((horizontal, vertical))
    }
}

impl Default for CamelVehicleComponent {
    fn default() -> Self {
        Self::new()
    }
}

/// Boat entity (re-export from boat_entity module)
pub use super::boat_entity::{BoatEntity, BoatVariant};

/// Minecart entity (re-export from minecart_entities module)
pub use super::minecart_entities::{MinecartEntity, MinecartType};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boat_status() {
        assert_eq!(BoatStatus::default(), BoatStatus::InAir);
    }

    #[test]
    fn test_boat_component() {
        let boat = BoatVehicleComponent::new(0.0);
        assert_eq!(boat.status, BoatStatus::InAir);
        assert_eq!(boat.gravity, 0.04);
    }

    #[test]
    fn test_boat_friction() {
        let mut boat = BoatVehicleComponent::new(0.0);
        
        boat.status = BoatStatus::InWater;
        assert!((boat.get_friction_multiplier() - 0.9).abs() < 0.001);
        
        boat.status = BoatStatus::UnderWater;
        assert!((boat.get_friction_multiplier() - 0.45).abs() < 0.001);
    }

    #[test]
    fn test_wind_charge_drag() {
        let wind_charge = WindChargeEntity::new(1);
        assert_eq!(wind_charge.get_drag(), 1.0);
    }

    #[test]
    fn test_boostable_component() {
        let mut component = BoostableVehicleComponent::new(1.0);
        
        // Not boosting initially
        assert!(!component.is_boosting());
        assert!((component.get_boost_multiplier() - 1.0).abs() < 0.001);
        
        // Start boost
        component.start_boost(20);
        assert!(component.is_boosting());
        
        // Tick to halfway (tick 10 of 20)
        for _ in 0..9 {
            component.tick_boost();
        }
        // At ~50% progress, sin(0.5 * PI) = 1.0, so multiplier = 1.0 + 1.15 * 1.0 = 2.15
        let multiplier = component.get_boost_multiplier();
        assert!(multiplier > 2.0 && multiplier < 2.2);
    }

    #[test]
    fn test_boost_reset() {
        let mut component = BoostableVehicleComponent::new(1.0);
        component.start_boost(10);
        assert!(component.is_boosting());
        
        component.reset_boost();
        assert!(!component.is_boosting());
    }

    #[test]
    fn test_camel_component() {
        let mut camel = CamelVehicleComponent::new();
        assert_eq!(camel.step_height, CamelVehicleComponent::DEFAULT_STEP_HEIGHT);
        
        // Test stationary state (negative last_pose_tick = sitting)
        camel.set_last_pose_tick(-1);
        assert!(camel.is_stationary(100));
        
        // Test standing state
        camel.set_last_pose_tick(100);
        assert!(camel.is_stationary(110)); // Within STANDING_TICKS
        assert!(!camel.is_stationary(200)); // After STANDING_TICKS
    }

    #[test]
    fn test_camel_dash() {
        let mut camel = CamelVehicleComponent::new();
        
        // Start dash at tick 100
        camel.start_dash_cooldown(100);
        
        // Should be in cooldown until tick 155 (100 + 55)
        assert!(camel.is_dash_cooldown(150));
        assert!(!camel.is_dash_cooldown(156));
    }

    #[test]
    fn test_camel_dash_velocity() {
        let camel = CamelVehicleComponent::new();
        
        // No dash with zero jump strength
        assert!(camel.calculate_dash_velocity(0.0, 1.0, 1.0, 1.0).is_none());
        
        // Full dash with 100% strength
        let (horizontal, vertical) = camel.calculate_dash_velocity(100.0, 0.1, 1.0, 1.0).unwrap();
        assert!(horizontal > 0.0);
        assert!(vertical > 0.0);
    }
}
