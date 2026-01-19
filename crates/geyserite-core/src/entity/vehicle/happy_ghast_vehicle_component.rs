//! Happy Ghast vehicle component
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HappyGhastVehicleComponent.java

/// Vehicle component for Happy Ghast entity (flying mount)
pub struct HappyGhastVehicleComponent {
    flying_speed: f32,
    move_speed: f32,
    camera_distance: f32,
    step_height: f32,
}

impl HappyGhastVehicleComponent {
    pub fn new(step_height: f32) -> Self {
        Self {
            flying_speed: 0.05,
            move_speed: 0.05,
            camera_distance: 8.0,
            step_height,
        }
    }

    pub fn on_mount(&mut self) {
        // TODO: Update player entity metadata
        // - SEAT_LOCK_RIDER_ROTATION = false
        // - SEAT_LOCK_RIDER_ROTATION_DEGREES = 181f
        // - SEAT_THIRD_PERSON_CAMERA_RADIUS = camera_distance
        // - SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING = camera_distance * 0.75
        // - CONTROLLING_RIDER_SEAT_INDEX = 0
    }

    pub fn on_dismount(&mut self) {
        // TODO: Reset player entity metadata to defaults
        // - SEAT_THIRD_PERSON_CAMERA_RADIUS to default
        // - SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING to default
        // - CONTROLLING_RIDER_SEAT_INDEX = 0
    }

    pub fn tick_vehicle(&mut self) {
        // TODO: Implement vehicle ticking
        // - Check if client controlled
        // - Load surrounding blocks
        // - Check for fluid
        // - Apply drag based on fluid type
        // - Call travel() with flying speed
        // - Apply motion multiplier
    }

    pub fn set_flying_speed(&mut self, speed: f32) {
        self.flying_speed = speed;
    }

    pub fn get_flying_speed(&self) -> f32 {
        self.flying_speed
    }

    pub fn set_camera_distance(&mut self, distance: f32) {
        self.camera_distance = distance;
    }

    pub fn get_camera_distance(&self) -> f32 {
        self.camera_distance
    }

    /// Get the move speed
    pub fn get_move_speed(&self) -> f32 {
        self.move_speed
    }

    /// Get the step height
    pub fn get_step_height(&self) -> f32 {
        self.step_height
    }
}
