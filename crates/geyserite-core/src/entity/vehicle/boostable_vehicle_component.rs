//! Boostable vehicle component for pigs and striders
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java
//!
//! Provides boost functionality for vehicles that can be sped up with items
//! (like pigs with carrot on a stick, or striders with warped fungus on a stick).

use std::f32::consts::PI;

use bedrock_protocol_rs::types::Vector3f;

use super::client_vehicle::VehicleComponentBase;
use super::vehicle_component::VehicleComponent;

/// Boostable vehicle component for pigs and striders.
///
/// Extends VehicleComponent with boost mechanics that temporarily increase speed.
pub struct BoostableVehicleComponent {
    /// Base vehicle component
    base: VehicleComponent,
    /// Total boost duration in ticks
    boost_length: i32,
    /// Current boost tick (starts at 1)
    boost_ticks: i32,
}

impl BoostableVehicleComponent {
    /// Create a new boostable vehicle component.
    ///
    /// # Arguments
    /// * `position` - Initial position
    /// * `width` - Entity width
    /// * `height` - Entity height
    /// * `step_height` - Maximum step-up height
    pub fn new(position: Vector3f, width: f64, height: f64, step_height: f32) -> Self {
        Self {
            base: VehicleComponent::new(position, width, height, step_height),
            boost_length: 0,
            boost_ticks: 1,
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

    /// Start a boost with the given duration.
    ///
    /// # Arguments
    /// * `boost_length` - Duration of the boost in ticks
    pub fn start_boost(&mut self, boost_length: i32) {
        self.boost_length = boost_length;
        self.boost_ticks = 1;
    }

    /// Get the current boost speed multiplier.
    ///
    /// Returns 1.0 when not boosting, up to ~2.15 at peak boost.
    /// The multiplier follows a sine curve for smooth acceleration/deceleration.
    pub fn get_boost_multiplier(&self) -> f32 {
        if self.is_boosting() {
            let progress = self.boost_ticks as f32 / self.boost_length as f32;
            1.0 + 1.15 * (progress * PI).sin()
        } else {
            1.0
        }
    }

    /// Check if currently boosting.
    pub fn is_boosting(&self) -> bool {
        self.boost_ticks <= self.boost_length
    }

    /// Tick the boost timer (call once per tick while boosting).
    pub fn tick_boost(&mut self) {
        if self.is_boosting() {
            self.boost_ticks += 1;
        }
    }

    /// Get remaining boost ticks.
    pub fn remaining_boost_ticks(&self) -> i32 {
        if self.is_boosting() {
            self.boost_length - self.boost_ticks
        } else {
            0
        }
    }
}

impl VehicleComponentBase for BoostableVehicleComponent {
    fn movement_speed(&self) -> f32 {
        self.base.movement_speed() * self.get_boost_multiplier()
    }

    fn can_float_while_ridden(&self) -> bool {
        self.base.can_float_while_ridden()
    }

    fn get_eye_height(&self) -> f32 {
        self.base.get_eye_height()
    }

    fn scale(&self) -> f32 {
        self.base.scale()
    }

    fn set_scale(&mut self, scale: f32) {
        self.base.set_scale(scale);
    }

    fn tick(&mut self) {
        self.tick_boost();
        self.base.tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boost_creation() {
        let component = BoostableVehicleComponent::new(Vector3f::ZERO, 0.9, 0.9, 0.5);
        assert!(!component.is_boosting());
        assert_eq!(component.get_boost_multiplier(), 1.0);
    }

    #[test]
    fn test_boost_multiplier() {
        let mut component = BoostableVehicleComponent::new(Vector3f::ZERO, 0.9, 0.9, 0.5);
        component.start_boost(100);

        assert!(component.is_boosting());
        assert_eq!(component.get_boost_multiplier(), 1.0 + 1.15 * (0.01 * PI).sin());

        // Tick halfway through
        for _ in 0..49 {
            component.tick_boost();
        }
        // At tick 50 of 100, should be at peak (sin(0.5 * PI) = 1)
        let multiplier = component.get_boost_multiplier();
        assert!((multiplier - 2.15).abs() < 0.1);
    }

    #[test]
    fn test_boost_ends() {
        let mut component = BoostableVehicleComponent::new(Vector3f::ZERO, 0.9, 0.9, 0.5);
        component.start_boost(10);

        for _ in 0..10 {
            assert!(component.is_boosting());
            component.tick_boost();
        }

        // After boost_length ticks, should no longer be boosting
        assert!(!component.is_boosting());
        assert_eq!(component.get_boost_multiplier(), 1.0);
    }
}
