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
}
