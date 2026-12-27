//! Horse jump calculations.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java

#[derive(Debug, Clone, Copy)]
pub struct HorseVehicleComponent {
    pub horse_jump_strength: f32,
    pub effect_jump_boost: i32,
    pub allow_stand_sliding: bool,
}

impl Default for HorseVehicleComponent {
    fn default() -> Self {
        Self { horse_jump_strength: 0.7, effect_jump_boost: 0, allow_stand_sliding: false }
    }
}

impl HorseVehicleComponent {
    pub fn jump_velocity(&self, multiplier: f32) -> f32 {
        self.horse_jump_strength * multiplier + self.effect_jump_boost as f32 * 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honey_does_not_weaken_the_jump_boost_effect() {
        let horse =
            HorseVehicleComponent { horse_jump_strength: 0.7, effect_jump_boost: 2, allow_stand_sliding: false };
        assert!((horse.jump_velocity(0.5) - 0.55).abs() < 1e-6);
    }
}
