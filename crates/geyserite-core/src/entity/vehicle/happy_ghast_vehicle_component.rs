//! Happy Ghast vehicle component
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java
//!
//! The Happy Ghast is a flying mount that can be controlled by players.
//! It has special camera handling for third-person view.

use bedrock_protocol_rs::types::entity_data_id;
use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

use crate::level::block::Fluid;
use crate::util::math::wrap_degrees_f32;

/// Default camera distance for normal riding (AttributeType.Builtin.CAMERA_DISTANCE.getDef())
const DEFAULT_CAMERA_DISTANCE: f32 = 4.0;

/// Vehicle component for Happy Ghast entity (flying mount)
///
/// Handles the special physics and camera behavior for the Happy Ghast,
/// including smooth third-person camera adjustments during flight.
pub struct HappyGhastVehicleComponent {
    /// Speed for flying movement
    flying_speed: f32,
    /// Base movement speed
    move_speed: f32,
    /// Third-person camera distance
    camera_distance: f32,
    /// Step height for stepping up blocks
    step_height: f32,
}

impl HappyGhastVehicleComponent {
    /// Create a new Happy Ghast vehicle component.
    ///
    /// # Arguments
    /// * `step_height` - Maximum step height for the ghast
    pub fn new(step_height: f32) -> Self {
        Self {
            flying_speed: 0.05,
            move_speed: 0.05,
            camera_distance: 8.0,
            step_height,
        }
    }

    /// Called when a player mounts the Happy Ghast.
    ///
    /// Returns metadata that should be applied to the player entity:
    /// - Unlocks rider rotation
    /// - Sets custom camera distance for better flying view
    /// - Sets the controlling rider seat index
    pub fn on_mount(&self) -> PlayerMetadataUpdate {
        let mut metadata = EntityDataMap::new();

        // Unlock rider rotation for free look while riding
        metadata.set(
            entity_data_id::SEAT_LOCK_RIDER_ROTATION,
            EntityDataValue::Byte(0), // false
        );
        metadata.set(
            entity_data_id::SEAT_LOCK_RIDER_ROTATION_DEGREES,
            EntityDataValue::Float(181.0), // Allows full rotation
        );

        // Set extended camera distance for better aerial view
        metadata.set(
            entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS,
            EntityDataValue::Float(self.camera_distance),
        );
        metadata.set(
            entity_data_id::SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING,
            EntityDataValue::Float(self.camera_distance * 0.75),
        );

        // Set this player as the controller
        metadata.set(
            entity_data_id::CONTROLLING_RIDER_SEAT_INDEX,
            EntityDataValue::Byte(0),
        );

        PlayerMetadataUpdate {
            metadata,
            reset_vehicle_input: true,
        }
    }

    /// Called when a player dismounts the Happy Ghast.
    ///
    /// Returns metadata that should be applied to reset the player entity:
    /// - Resets camera distance to default
    /// - Clears controlling rider seat index
    pub fn on_dismount(&self) -> PlayerMetadataUpdate {
        let mut metadata = EntityDataMap::new();

        // Reset camera to default distance
        metadata.set(
            entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS,
            EntityDataValue::Float(DEFAULT_CAMERA_DISTANCE),
        );
        metadata.set(
            entity_data_id::SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING,
            EntityDataValue::Float(self.camera_distance * 0.75),
        );

        // Clear controlling rider
        metadata.set(
            entity_data_id::CONTROLLING_RIDER_SEAT_INDEX,
            EntityDataValue::Byte(0),
        );

        PlayerMetadataUpdate {
            metadata,
            reset_vehicle_input: false,
        }
    }

    /// Updates the ghast's rotation based on rider input.
    ///
    /// The Happy Ghast has smoother rotation than most mounts (0.08 factor).
    ///
    /// # Arguments
    /// * `current_yaw` - Current yaw of the ghast
    /// * `rider_yaw` - Yaw of the riding player
    ///
    /// # Returns
    /// The new yaw value for the ghast
    pub fn update_rotation(&self, current_yaw: f32, rider_yaw: f32) -> f32 {
        current_yaw + wrap_degrees_f32(rider_yaw - current_yaw) * 0.08
    }

    /// Tick the vehicle physics while being ridden.
    ///
    /// Returns the tick result which includes motion modifications.
    ///
    /// # Arguments
    /// * `is_client_controlled` - Whether the client is controlling this vehicle
    /// * `current_motion` - Current motion vector (x, y, z)
    /// * `fluid` - The fluid type the ghast is in (if any)
    pub fn tick_vehicle(
        &mut self,
        is_client_controlled: bool,
        current_motion: (f32, f32, f32),
        fluid: Fluid,
    ) -> VehicleTickResult {
        if !is_client_controlled {
            return VehicleTickResult {
                new_motion: current_motion,
                travel_speed: 0.0,
            };
        }

        // Calculate drag based on fluid type (LivingEntity#travelFlying)
        let drag = match fluid {
            Fluid::Water => 0.8,
            Fluid::Lava => 0.5,
            Fluid::Empty => 0.91,
        };

        // Travel speed for Happy Ghast (flyingSpeed * 5.0 / 3.0)
        let travel_speed = self.flying_speed * 5.0 / 3.0;

        // Apply drag to motion
        let new_motion = (
            current_motion.0 * drag,
            current_motion.1 * drag,
            current_motion.2 * drag,
        );

        VehicleTickResult {
            new_motion,
            travel_speed,
        }
    }

    /// Set the flying speed
    pub fn set_flying_speed(&mut self, speed: f32) {
        self.flying_speed = speed;
    }

    /// Get the flying speed
    pub fn get_flying_speed(&self) -> f32 {
        self.flying_speed
    }

    /// Set the camera distance
    pub fn set_camera_distance(&mut self, distance: f32) {
        self.camera_distance = distance;
    }

    /// Get the camera distance
    pub fn get_camera_distance(&self) -> f32 {
        self.camera_distance
    }

    /// Get the move speed
    pub fn get_move_speed(&self) -> f32 {
        self.move_speed
    }

    /// Set the move speed
    pub fn set_move_speed(&mut self, speed: f32) {
        self.move_speed = speed;
    }

    /// Get the step height
    pub fn get_step_height(&self) -> f32 {
        self.step_height
    }
}

/// Metadata update to be applied to the player entity
pub struct PlayerMetadataUpdate {
    /// The metadata to apply
    pub metadata: EntityDataMap,
    /// Whether to reset the vehicle input to zero
    pub reset_vehicle_input: bool,
}

/// Result of a vehicle tick
pub struct VehicleTickResult {
    /// New motion vector after applying drag
    pub new_motion: (f32, f32, f32),
    /// Speed to use for travel calculations
    pub travel_speed: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let component = HappyGhastVehicleComponent::new(1.0);
        assert_eq!(component.flying_speed, 0.05);
        assert_eq!(component.move_speed, 0.05);
        assert_eq!(component.camera_distance, 8.0);
        assert_eq!(component.step_height, 1.0);
    }

    #[test]
    fn test_on_mount_metadata() {
        let component = HappyGhastVehicleComponent::new(1.0);
        let update = component.on_mount();

        // Check that camera distance is set
        assert!(update.metadata.get(entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS).is_some());
        assert!(update.reset_vehicle_input);
    }

    #[test]
    fn test_on_dismount_metadata() {
        let component = HappyGhastVehicleComponent::new(1.0);
        let update = component.on_dismount();

        // Check that camera distance is reset to default
        if let Some(EntityDataValue::Float(distance)) =
            update.metadata.get(entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS)
        {
            assert_eq!(*distance, DEFAULT_CAMERA_DISTANCE);
        } else {
            panic!("Expected Float value for camera radius");
        }
    }

    #[test]
    fn test_rotation_update() {
        let component = HappyGhastVehicleComponent::new(1.0);

        // Rotation should move slowly towards target (0.08 factor)
        let new_yaw = component.update_rotation(0.0, 90.0);
        assert!((new_yaw - 7.2).abs() < 0.01); // 90 * 0.08 = 7.2
    }

    #[test]
    fn test_tick_vehicle_drag() {
        let mut component = HappyGhastVehicleComponent::new(1.0);

        // In air (Empty fluid), drag is 0.91
        let result = component.tick_vehicle(true, (1.0, 1.0, 1.0), Fluid::Empty);
        assert!((result.new_motion.0 - 0.91).abs() < 0.01);

        // In water, drag is 0.8
        let result = component.tick_vehicle(true, (1.0, 1.0, 1.0), Fluid::Water);
        assert!((result.new_motion.0 - 0.8).abs() < 0.01);

        // In lava, drag is 0.5
        let result = component.tick_vehicle(true, (1.0, 1.0, 1.0), Fluid::Lava);
        assert!((result.new_motion.0 - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_tick_vehicle_not_controlled() {
        let mut component = HappyGhastVehicleComponent::new(1.0);

        // When not client controlled, should return original motion
        let result = component.tick_vehicle(false, (1.0, 2.0, 3.0), Fluid::Empty);
        assert_eq!(result.new_motion, (1.0, 2.0, 3.0));
        assert_eq!(result.travel_speed, 0.0);
    }
}
