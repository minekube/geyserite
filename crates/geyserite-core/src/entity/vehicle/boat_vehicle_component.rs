//! Boat-specific steering and buoyancy state.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoatVehicleComponent.java

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoatStatus { InWater, UnderWater, UnderFlowingWater, OnLand, InAir }

#[derive(Debug, Clone, Copy)]
pub struct BoatVehicleComponent {
    pub status: BoatStatus,
    pub old_status: BoatStatus,
    pub water_level: f64,
    pub land_friction: f32,
    pub last_yd: f64,
    pub delta_rotation: f32,
}

impl Default for BoatVehicleComponent {
    fn default() -> Self {
        Self { status: BoatStatus::InAir, old_status: BoatStatus::InAir, water_level: f64::MIN, land_friction: 0.0, last_yd: 0.0, delta_rotation: 0.0 }
    }
}

impl BoatVehicleComponent {
    /// Java `controlBoat`: returns added horizontal motion and updates yaw.
    pub fn control(&mut self, yaw: f32, input: (f32, f32)) -> (f32, f32, f32, bool, bool) {
        let up = input.1 > 0.35;
        let down = input.1 < -0.35;
        let left = input.0 > 0.35;
        let right = input.0 < -0.35;
        if left { self.delta_rotation -= 1.0; }
        if right { self.delta_rotation += 1.0; }
        let mut acceleration = if right != left && !up && !down { 0.005 } else { 0.0 };
        if up { acceleration += 0.04; }
        if down { acceleration -= 0.005; }
        let new_yaw = yaw + self.delta_rotation;
        let radians = -(new_yaw - 90.0).to_radians();
        (new_yaw, radians.sin() * acceleration, radians.cos() * acceleration, right && !left || up, left && !right || up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forward_boat_input_sets_both_paddles_and_uses_java_acceleration() {
        let mut boat = BoatVehicleComponent::default();
        let (_, x, z, left, right) = boat.control(90.0, (0.0, 1.0));
        assert!(x.abs() < 1e-6);
        assert!((z - 0.04).abs() < 1e-6);
        assert!(left && right);
    }
}
