//! Happy Ghast flying component values.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java

#[derive(Debug, Clone, Copy)]
pub struct HappyGhastVehicleComponent {
    pub flying_speed: f32,
    pub move_speed: f32,
    pub camera_distance: f32,
}

impl Default for HappyGhastVehicleComponent {
    fn default() -> Self {
        Self { flying_speed: 0.05, move_speed: 0.05, camera_distance: 8.0 }
    }
}
