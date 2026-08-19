//! Client vehicle interface
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/ClientVehicle.java

use bedrock_protocol_rs::types::{Vector2f, Vector3f};

use super::vehicle_component::VehicleComponent;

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
    fn vehicle_component(&self) -> Option<&VehicleComponent>;

    /// Get a mutable reference to the vehicle component.
    fn vehicle_component_mut(&mut self) -> Option<&mut VehicleComponent>;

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

/// Base trait for vehicle component implementations.
///
/// This trait defines the common interface for vehicle components
/// that handle physics simulation. It provides defaults that match
/// the Java VehicleComponent class defaults.
pub trait VehicleComponentBase {
    /// Get the movement speed attribute value.
    fn movement_speed(&self) -> f32;

    /// Check if this vehicle can float while being ridden.
    ///
    /// When true, the vehicle will apply upward motion when submerged
    /// past a certain depth, allowing it to float on water/lava.
    ///
    /// Default: false (matches Java VehicleComponent.canFloatWhileRidden())
    ///
    /// TODO: Blocked on the fluid-movement tick loop not being ported yet.
    /// Java gates an extra buoyancy motion boost on this flag in
    /// `VehicleComponent.fluidMovement()` (upstream `VehicleComponent.java:439`:
    /// `if (canFloatWhileRidden() && height > ...) vehicle.setMotion(...add(0, 0.04f, 0))`).
    /// This trait method and its per-type overrides are ported and correct, but
    /// nothing currently calls `can_float_while_ridden()` from a tick loop - the
    /// client-side vehicle water-movement simulation itself
    /// (`VehicleComponent.tickVehicle()`/`fluidMovement()`/`travel()`) hasn't been
    /// ported. `get_fluid_gravity()` in `vehicle_component.rs` is a related
    /// already-ported helper that's similarly unused until that tick loop exists.
    fn can_float_while_ridden(&self) -> bool {
        false
    }

    /// Get the eye height for fluid depth calculations.
    ///
    /// Used to determine how deep the vehicle is submerged for
    /// floating calculations.
    ///
    /// Default: 0 (matches Java VehicleComponent.getEyeHeight())
    fn get_eye_height(&self) -> f32 {
        0.0
    }

    /// Get the current scale factor.
    ///
    /// Affects bounding box calculations and fluid depth thresholds.
    fn scale(&self) -> f32 {
        1.0
    }

    /// Set the scale factor.
    fn set_scale(&mut self, scale: f32);

    /// Called every tick while the vehicle is being ridden.
    ///
    /// Subclasses override this to implement vehicle-specific behavior.
    fn tick(&mut self) {
        // Default implementation does nothing
    }
}
