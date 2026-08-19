//! Nautilus vehicle component
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java
//!
//! The Nautilus is a rideable water creature that can dash underwater.

use bedrock_protocol_rs::types::EntityDataMap;
use bedrock_protocol_rs::types::EntityFlag;

use crate::util::math::wrap_degrees_f32;

/// Vehicle component for nautilus entities (rideable water creatures)
///
/// Nautilus mounts have special behavior including:
/// - Water-based movement with no fluid push
/// - Dash ability with cooldown
/// - Custom rotation smoothing
pub struct NautilusVehicleComponent {
    /// Cooldown ticks remaining before next dash
    dash_cooldown: i32,
    /// Step height for stepping up blocks
    step_height: f32,
    /// Movement speed
    move_speed: f32,
}

impl NautilusVehicleComponent {
    /// Create a new Nautilus vehicle component.
    ///
    /// # Arguments
    /// * `step_height` - Maximum step height for the nautilus
    /// * `default_speed` - Default movement speed
    pub fn new(step_height: f32, default_speed: f32) -> Self {
        Self {
            dash_cooldown: 0,
            step_height,
            move_speed: default_speed,
        }
    }

    /// Matches Java: `NautilusVehicleComponent.isPushedByFluid()` returns false
    /// (overrides the base `VehicleComponent` default of true).
    pub fn is_pushed_by_fluid(&self) -> bool {
        false
    }

    /// Tick the vehicle physics while being ridden.
    ///
    /// Returns the entity flag updates and whether metadata needs to be sent.
    pub fn tick_vehicle(&mut self) -> NautilusTickResult {
        let has_dash_cooldown = self.dash_cooldown > 0;

        // Decrement cooldown
        if self.dash_cooldown > 0 {
            self.dash_cooldown -= 1;
        }

        // Return flag update
        NautilusTickResult {
            has_dash_cooldown,
            needs_metadata_update: true,
        }
    }

    /// Set the dash cooldown.
    ///
    /// Only sets if cooldown is currently 0, otherwise ignores.
    /// Returns whether the flag changed and metadata needs to be sent.
    pub fn set_dash_cooldown(&mut self, cooldown: i32) -> NautilusFlagUpdate {
        let old_has_cooldown = self.dash_cooldown > 0;

        // Only set cooldown if not already on cooldown
        if self.dash_cooldown == 0 {
            self.dash_cooldown = cooldown;
        }

        let new_has_cooldown = self.dash_cooldown > 0;

        NautilusFlagUpdate {
            has_dash_cooldown: new_has_cooldown,
            flag_changed: old_has_cooldown != new_has_cooldown,
        }
    }

    /// Called when the player dismounts the nautilus.
    ///
    /// Returns flag update to clear the dash cooldown indicator.
    pub fn on_dismount(&mut self) -> NautilusFlagUpdate {
        let old_has_cooldown = self.dash_cooldown > 0;

        // Clear internal cooldown state isn't needed, but flag should be false
        NautilusFlagUpdate {
            has_dash_cooldown: false,
            flag_changed: old_has_cooldown, // Only changed if we had cooldown
        }
    }

    /// Updates the nautilus rotation based on rider input.
    ///
    /// The Nautilus has moderate rotation smoothing (0.5 factor).
    ///
    /// # Arguments
    /// * `current_yaw` - Current yaw of the nautilus
    /// * `rider_yaw` - Yaw of the riding player
    ///
    /// # Returns
    /// The new yaw value for the nautilus
    pub fn update_rotation(&self, current_yaw: f32, rider_yaw: f32) -> f32 {
        current_yaw + wrap_degrees_f32(rider_yaw - current_yaw) * 0.5
    }

    /// Calculate the input vector for water movement.
    ///
    /// Applies dash boost based on jump strength.
    ///
    /// # Arguments
    /// * `base_input` - Base input velocity from normal movement
    /// * `jump_strength` - Jump strength from player (0-100)
    /// * `player_pitch` - Player's pitch angle
    /// * `player_yaw` - Player's yaw angle
    /// * `is_in_water` - Whether the nautilus is in water
    /// * `velocity_multiplier` - Multiplier from block effects
    /// * `movement_efficiency` - Movement efficiency attribute
    ///
    /// # Returns
    /// Modified input velocity and whether dash was triggered
    pub fn get_input_vector(
        &mut self,
        base_input: (f32, f32, f32),
        jump_strength: f32,
        player_pitch: f32,
        player_yaw: f32,
        is_in_water: bool,
        velocity_multiplier: f32,
        movement_efficiency: f32,
    ) -> NautilusInputResult {
        let mut input = base_input;
        let mut triggered_dash = false;

        // Process dash if jump strength > 0
        // Note: We don't check dash cooldown here because the server sends metadata
        // update that sets the cooldown before we process the input
        if jump_strength > 0.0 {
            // Calculate view vector from player rotation
            let view_vector = calculate_view_vector(player_pitch, player_yaw);

            // Calculate strength modifier
            let strength = velocity_multiplier + movement_efficiency * (1.0 - velocity_multiplier);
            let jump_factor = if jump_strength >= 90.0 {
                1.0
            } else {
                0.4 + 0.4 * jump_strength / 90.0
            };

            // Water vs land dash multiplier
            let water_factor = if is_in_water { 1.2 } else { 0.5 };

            // Apply dash boost
            let boost = water_factor * jump_factor * self.move_speed * strength;
            input.0 += view_vector.0 * boost;
            input.1 += view_vector.1 * boost;
            input.2 += view_vector.2 * boost;

            triggered_dash = true;
        }

        NautilusInputResult {
            velocity: input,
            triggered_dash,
            cooldown_to_set: if triggered_dash { 40 } else { 0 },
        }
    }

    /// Handle water movement.
    ///
    /// Returns the new motion after applying water drag.
    pub fn water_movement(&self, current_motion: (f32, f32, f32)) -> (f32, f32, f32) {
        // Apply 0.9 drag in water
        (
            current_motion.0 * 0.9,
            current_motion.1 * 0.9,
            current_motion.2 * 0.9,
        )
    }

    /// Check if there is an active dash cooldown
    pub fn has_dash_cooldown(&self) -> bool {
        self.dash_cooldown > 0
    }

    /// Get the current dash cooldown
    pub fn get_dash_cooldown(&self) -> i32 {
        self.dash_cooldown
    }

    /// Get the step height
    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    /// Get the move speed
    pub fn move_speed(&self) -> f32 {
        self.move_speed
    }

    /// Set the move speed
    pub fn set_move_speed(&mut self, speed: f32) {
        self.move_speed = speed;
    }

    /// Apply flag updates to an entity data map
    pub fn apply_flags_to_metadata(metadata: &mut EntityDataMap, has_dash_cooldown: bool) {
        metadata.set_flag(EntityFlag::HasDashCooldown, has_dash_cooldown);
    }
}

/// Calculate view vector from pitch and yaw
fn calculate_view_vector(pitch: f32, yaw: f32) -> (f32, f32, f32) {
    let pitch_rad = pitch.to_radians();
    let yaw_rad = yaw.to_radians();

    let cos_pitch = pitch_rad.cos();
    let sin_pitch = pitch_rad.sin();
    let sin_yaw = yaw_rad.sin();
    let cos_yaw = yaw_rad.cos();

    (
        -sin_yaw * cos_pitch,
        -sin_pitch,
        cos_yaw * cos_pitch,
    )
}

/// Result of a nautilus tick
pub struct NautilusTickResult {
    /// Whether the dash cooldown flag should be set
    pub has_dash_cooldown: bool,
    /// Whether metadata needs to be sent
    pub needs_metadata_update: bool,
}

/// Result of setting a flag
pub struct NautilusFlagUpdate {
    /// New value of the dash cooldown flag
    pub has_dash_cooldown: bool,
    /// Whether the flag value changed
    pub flag_changed: bool,
}

/// Result of calculating input velocity
pub struct NautilusInputResult {
    /// Modified velocity
    pub velocity: (f32, f32, f32),
    /// Whether a dash was triggered
    pub triggered_dash: bool,
    /// Cooldown to set (0 if no dash)
    pub cooldown_to_set: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let component = NautilusVehicleComponent::new(1.0, 0.5);
        assert_eq!(component.dash_cooldown, 0);
        assert_eq!(component.step_height, 1.0);
        assert_eq!(component.move_speed, 0.5);
    }

    #[test]
    fn test_is_pushed_by_fluid() {
        let component = NautilusVehicleComponent::new(1.0, 0.5);
        assert!(!component.is_pushed_by_fluid());
    }

    #[test]
    fn test_tick_vehicle_decrements_cooldown() {
        let mut component = NautilusVehicleComponent::new(1.0, 0.5);
        component.dash_cooldown = 5;

        let result = component.tick_vehicle();
        assert!(result.has_dash_cooldown); // Was true before decrement
        assert_eq!(component.dash_cooldown, 4);

        // Continue until zero
        for _ in 0..4 {
            component.tick_vehicle();
        }
        let result = component.tick_vehicle();
        assert!(!result.has_dash_cooldown);
        assert_eq!(component.dash_cooldown, 0);
    }

    #[test]
    fn test_set_dash_cooldown() {
        let mut component = NautilusVehicleComponent::new(1.0, 0.5);

        // Set cooldown when zero
        let update = component.set_dash_cooldown(40);
        assert!(update.has_dash_cooldown);
        assert!(update.flag_changed);
        assert_eq!(component.dash_cooldown, 40);

        // Try to set again while still on cooldown - should be ignored
        let update = component.set_dash_cooldown(50);
        assert!(update.has_dash_cooldown);
        assert!(!update.flag_changed); // No change
        assert_eq!(component.dash_cooldown, 40); // Unchanged
    }

    #[test]
    fn test_on_dismount() {
        let mut component = NautilusVehicleComponent::new(1.0, 0.5);
        component.dash_cooldown = 20;

        let update = component.on_dismount();
        assert!(!update.has_dash_cooldown);
        assert!(update.flag_changed); // Changed from true to false
    }

    #[test]
    fn test_rotation_update() {
        let component = NautilusVehicleComponent::new(1.0, 0.5);

        // Rotation should move moderately towards target (0.5 factor)
        let new_yaw = component.update_rotation(0.0, 90.0);
        assert!((new_yaw - 45.0).abs() < 0.01); // 90 * 0.5 = 45
    }

    #[test]
    fn test_water_movement_drag() {
        let component = NautilusVehicleComponent::new(1.0, 0.5);

        let result = component.water_movement((1.0, 1.0, 1.0));
        assert!((result.0 - 0.9).abs() < 0.01);
        assert!((result.1 - 0.9).abs() < 0.01);
        assert!((result.2 - 0.9).abs() < 0.01);
    }

    #[test]
    fn test_get_input_vector_no_jump() {
        let mut component = NautilusVehicleComponent::new(1.0, 0.5);

        let result = component.get_input_vector(
            (1.0, 0.0, 1.0), // base input
            0.0,             // no jump
            0.0,             // pitch
            0.0,             // yaw
            true,            // in water
            1.0,             // velocity multiplier
            1.0,             // movement efficiency
        );

        // No dash, velocity unchanged
        assert!(!result.triggered_dash);
        assert_eq!(result.velocity, (1.0, 0.0, 1.0));
        assert_eq!(result.cooldown_to_set, 0);
    }

    #[test]
    fn test_get_input_vector_with_jump() {
        let mut component = NautilusVehicleComponent::new(1.0, 0.5);

        let result = component.get_input_vector(
            (0.0, 0.0, 0.0), // base input
            50.0,            // jump strength
            0.0,             // pitch
            0.0,             // yaw (facing positive Z)
            true,            // in water
            1.0,             // velocity multiplier
            1.0,             // movement efficiency
        );

        // Dash triggered, velocity modified
        assert!(result.triggered_dash);
        assert_eq!(result.cooldown_to_set, 40);
        // With yaw=0 and pitch=0, view vector is (0, 0, 1)
        // So Z should have some positive velocity
        assert!(result.velocity.2 > 0.0);
    }

    #[test]
    fn test_view_vector_calculation() {
        // Looking straight ahead (yaw=0, pitch=0) should give (0, 0, 1)
        let view = calculate_view_vector(0.0, 0.0);
        assert!(view.0.abs() < 0.01); // X ~= 0
        assert!(view.1.abs() < 0.01); // Y ~= 0
        assert!((view.2 - 1.0).abs() < 0.01); // Z ~= 1

        // Looking up (pitch=-90) should give (0, 1, 0)
        let view = calculate_view_vector(-90.0, 0.0);
        assert!(view.0.abs() < 0.01);
        assert!((view.1 - 1.0).abs() < 0.01);
        assert!(view.2.abs() < 0.01);
    }
}
