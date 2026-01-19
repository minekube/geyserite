//! Nautilus vehicle component
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java

/// Vehicle component for nautilus entities (rideable water creatures)
pub struct NautilusVehicleComponent {
    dash_cooldown: i32,
    step_height: f32,
    move_speed: f32,
}

impl NautilusVehicleComponent {
    pub fn new(step_height: f32, default_speed: f32) -> Self {
        Self {
            dash_cooldown: 0,
            step_height,
            move_speed: default_speed,
        }
    }

    pub fn is_pushed_by_fluid(&self) -> bool {
        false
    }

    pub fn tick_vehicle(&mut self) {
        // TODO: Implement vehicle ticking
        // - Update HAS_DASH_COOLDOWN flag
        // - Update bedrock metadata
        // - Call super.tickVehicle()
        // - Decrement dash_cooldown

        if self.dash_cooldown > 0 {
            self.dash_cooldown -= 1;
        }
    }

    pub fn set_dash_cooldown(&mut self, cooldown: i32) {
        if self.dash_cooldown == 0 {
            self.dash_cooldown = cooldown;
        }
        // TODO: Set EntityFlag.HAS_DASH_COOLDOWN and update metadata
    }

    pub fn on_dismount(&mut self) {
        // TODO: Clear HAS_DASH_COOLDOWN flag and update metadata
    }

    /// Get the step height
    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    /// Get the move speed
    pub fn move_speed(&self) -> f32 {
        self.move_speed
    }
}
