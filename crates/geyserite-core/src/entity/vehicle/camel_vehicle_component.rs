//! Camel-specific sitting and dash movement state.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java

#[derive(Debug, Clone, Copy)]
pub struct CamelVehicleComponent {
    pub horse_jump_strength: f32,
    pub last_pose_tick: i64,
    pub dash_tick: u64,
    pub effect_jump_boost: i32,
}

impl Default for CamelVehicleComponent {
    fn default() -> Self {
        Self { horse_jump_strength: 0.42, last_pose_tick: 0, dash_tick: 0, effect_jump_boost: 0 }
    }
}

impl CamelVehicleComponent {
    pub const STANDING_TICKS: i64 = 52;
    pub const DASH_TICKS: u64 = 55;

    pub fn start_dash_cooldown(&mut self, ticks: u64) {
        self.dash_tick = ticks + Self::DASH_TICKS;
    }

    pub fn is_stationary(&self, game_ticks: i64) -> bool {
        self.last_pose_tick < 0 || game_ticks < self.last_pose_tick + Self::STANDING_TICKS
    }

    pub fn jump_velocity(&self, multiplier: f32) -> f32 {
        self.horse_jump_strength * multiplier + self.effect_jump_boost as f32 * 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_window_is_exactly_fifty_two_ticks() {
        let camel = CamelVehicleComponent { last_pose_tick: 100, ..Default::default() };
        assert!(camel.is_stationary(151));
        assert!(!camel.is_stationary(152));
    }
}
