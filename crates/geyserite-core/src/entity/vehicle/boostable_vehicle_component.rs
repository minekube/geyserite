//! Pig and Strider boost state.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/BoostableVehicleComponent.java

use bedrock_protocol_rs::types::trig_math;

#[derive(Debug, Clone, Copy)]
pub struct BoostableVehicleComponent {
    boost_length: i32,
    boost_ticks: i32,
}

impl Default for BoostableVehicleComponent {
    fn default() -> Self {
        Self { boost_length: 0, boost_ticks: 1 }
    }
}

impl BoostableVehicleComponent {
    pub fn start_boost(&mut self, length: i32) {
        self.boost_length = length;
        self.boost_ticks = 1;
    }

    pub fn is_boosting(&self) -> bool {
        self.boost_ticks <= self.boost_length
    }

    pub fn boost_multiplier(&self) -> f32 {
        if self.is_boosting() {
            let progress = self.boost_ticks as f32 / self.boost_length as f32;
            1.0 + 1.15 * trig_math::sin(f64::from(progress) * std::f64::consts::PI)
        } else {
            1.0
        }
    }

    pub fn tick_boost(&mut self) {
        if self.is_boosting() {
            self.boost_ticks += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boost_has_java_sine_peak_and_stops_after_length() {
        let mut boost = BoostableVehicleComponent::default();
        boost.start_boost(10);
        for _ in 0..4 {
            boost.tick_boost();
        }
        assert!((boost.boost_multiplier() - 2.15).abs() < 0.001);
        for _ in 0..6 {
            boost.tick_boost();
        }
        assert!(!boost.is_boosting());
        assert_eq!(boost.boost_multiplier(), 1.0);
    }
}
