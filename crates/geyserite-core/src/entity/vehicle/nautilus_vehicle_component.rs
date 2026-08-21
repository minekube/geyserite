//! Nautilus dash state.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/NautilusVehicleComponent.java

#[derive(Debug, Clone, Copy)]
pub struct NautilusVehicleComponent {
    pub dash_cooldown: i32,
    pub move_speed: f32,
    pub movement_efficiency: f64,
}

impl NautilusVehicleComponent {
    pub fn new(move_speed: f32) -> Self {
        Self { dash_cooldown: 0, move_speed, movement_efficiency: 0.0 }
    }

    pub fn set_dash_cooldown(&mut self, cooldown: i32) {
        if self.dash_cooldown == 0 { self.dash_cooldown = cooldown; }
    }

    pub fn tick(&mut self) {
        if self.dash_cooldown > 0 { self.dash_cooldown -= 1; }
    }

    pub fn jump_scale(raw: f32) -> f32 {
        if raw >= 90.0 { 1.0 } else { 0.4 + 0.4 * raw / 90.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_does_not_overwrite_an_existing_cooldown() {
        let mut nautilus = NautilusVehicleComponent::new(0.1);
        nautilus.set_dash_cooldown(40);
        nautilus.set_dash_cooldown(10);
        assert_eq!(nautilus.dash_cooldown, 40);
    }
}
