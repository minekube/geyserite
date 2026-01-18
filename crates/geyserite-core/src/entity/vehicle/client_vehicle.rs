//! Client vehicle interface
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/ClientVehicle.java

use bedrock_protocol_rs::types::{Vector2f, Vector3f};

/// Interface for entities that can be ridden and controlled by the client.
///
/// This trait provides the common functionality needed for client-side
/// vehicle physics simulation. Entities implementing this trait can be
/// steered by the Bedrock client.
pub trait ClientVehicle {
    /// Get the vehicle component for this entity.
    ///
    /// Returns a reference to the VehicleComponent that handles
    /// the physics simulation.
    fn vehicle_component(&self) -> Option<&dyn VehicleComponentBase>;

    /// Get a mutable reference to the vehicle component.
    fn vehicle_component_mut(&mut self) -> Option<&mut dyn VehicleComponentBase>;

    /// Get the movement input for this vehicle.
    ///
    /// Converts 2D directional input (forward/strafe) to 3D movement vector.
    /// MojMap: LivingEntity#getRiddenInput
    ///
    /// # Arguments
    /// * `input` - The 2D input vector (x = strafe, y = forward)
    ///
    /// # Returns
    /// A 3D movement vector
    fn get_ridden_input(&self, input: Vector2f) -> Vector3f;

    /// Get the vehicle's movement speed.
    ///
    /// MojMap: LivingEntity#getRiddenSpeed
    fn get_vehicle_speed(&self) -> f32;

    /// Check if this vehicle is client-controlled.
    ///
    /// MojMap: Mob#getControllingPassenger
    ///
    /// Returns true if the local player is the controlling passenger.
    fn is_client_controlled(&self) -> bool;

    /// Check if this vehicle can walk on lava.
    ///
    /// Default: false
    fn can_walk_on_lava(&self) -> bool {
        false
    }

    /// Check if this vehicle can climb blocks.
    ///
    /// Default: true
    fn can_climb(&self) -> bool {
        true
    }
}

/// Base trait for vehicle components.
///
/// This trait defines the common interface for all vehicle physics components.
pub trait VehicleComponentBase: Send + Sync {
    /// Get the movement speed of this vehicle
    fn movement_speed(&self) -> f32;

    /// Check if vehicle can float while ridden
    fn can_float_while_ridden(&self) -> bool;

    /// Get the eye height for water floating calculations
    fn get_eye_height(&self) -> f32;

    /// Get the current scale factor
    fn scale(&self) -> f32;

    /// Set the scale factor
    fn set_scale(&mut self, scale: f32);

    /// Tick the vehicle physics (called each game tick)
    fn tick(&mut self);
}
