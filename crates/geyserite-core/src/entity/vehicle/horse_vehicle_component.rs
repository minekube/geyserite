//! Horse vehicle component with jump mechanics
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java

use crate::entity::horse::{AbstractHorseEntity, SkeletonHorseEntity};
use crate::entity::vehicle::{VehicleComponent, VehicleContext};
use bedrock_protocol_rs::types::entity::EntityFlag;
use bedrock_protocol_rs::types::Vec3;
use geyserite_protocol_java::data::effect::Effect;

/// Horse vehicle component handling horse-specific movement
pub struct HorseVehicleComponent {
    base: VehicleComponent<AbstractHorseEntity>,
    horse_jump_strength: f32,
    effect_jump_boost: i32,
    allow_stand_sliding: bool,
}

impl HorseVehicleComponent {
    /// Creates a new horse vehicle component
    pub fn new(vehicle: AbstractHorseEntity) -> Self {
        Self {
            base: VehicleComponent::new(vehicle, 1.5),
            horse_jump_strength: 0.7, // Not sent by vanilla Java server when spawned
            effect_jump_boost: 0,
            allow_stand_sliding: false,
        }
    }

    /// Sets the horse jump strength
    pub fn set_horse_jump_strength(&mut self, strength: f32) {
        self.horse_jump_strength = strength;
    }

    /// Sets whether to allow sliding while standing
    pub fn set_allow_stand_sliding(&mut self, allow: bool) {
        self.allow_stand_sliding = allow;
    }

    /// Ticks the vehicle
    pub fn tick_vehicle(&mut self) {
        if !self.base.vehicle().get_flag(EntityFlag::Standing) {
            self.allow_stand_sliding = false;
        }

        self.base.tick_vehicle();
    }

    /// Gets the input vector for horse movement
    pub fn get_input_vector(
        &self,
        ctx: &VehicleContext<AbstractHorseEntity>,
        speed: f32,
        input: Vec3,
    ) -> Vec3 {
        let player = self.base.vehicle().session().player_entity();
        let jump_leap_strength = player.vehicle_jump_strength();

        if self.base.vehicle().is_on_ground()
            && jump_leap_strength == 0.0
            && self.base.vehicle().get_flag(EntityFlag::Standing)
            && !self.allow_stand_sliding
        {
            return Vec3::new(0.0, 0.0, 0.0);
        }

        player.set_vehicle_jump_strength(0.0);

        let mut input_velocity = self.base.get_input_vector(ctx, speed, input);

        if self.base.vehicle().is_on_ground() && jump_leap_strength > 0.0 {
            let normalized_strength = if jump_leap_strength >= 90.0 {
                1.0
            } else {
                0.4 + 0.4 * jump_leap_strength / 90.0
            };

            let jump_strength =
                self.horse_jump_strength * self.get_jump_velocity_multiplier(ctx)
                    + (self.effect_jump_boost as f32 * 0.1);

            input_velocity = Vec3::new(input_velocity.x, jump_strength, input_velocity.z);

            if input.z > 0.0 {
                let yaw_rad = self.base.vehicle().yaw() * 0.017453292;
                input_velocity = Vec3::new(
                    input_velocity.x - 0.4 * yaw_rad.sin() * normalized_strength,
                    input_velocity.y,
                    input_velocity.z + 0.4 * yaw_rad.cos() * normalized_strength,
                );
            }
        }

        input_velocity
    }

    /// Gets jump velocity multiplier
    fn get_jump_velocity_multiplier(&self, ctx: &VehicleContext<AbstractHorseEntity>) -> f32 {
        // Placeholder - implement based on context
        1.0
    }

    /// Gets water slow down factor
    pub fn get_water_slow_down(&self) -> f32 {
        if self.base.vehicle().is::<SkeletonHorseEntity>() {
            0.96
        } else {
            self.base.get_water_slow_down()
        }
    }

    /// Sets entity effect
    pub fn set_effect(&mut self, effect: Effect, effect_amplifier: i32) {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = effect_amplifier + 1;
        } else {
            self.base.set_effect(effect, effect_amplifier);
        }
    }

    /// Removes entity effect
    pub fn remove_effect(&mut self, effect: Effect) {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = 0;
        } else {
            self.base.remove_effect(effect);
        }
    }

    /// Returns true to allow horses/camels to float on water
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    pub fn can_float_while_ridden(&self) -> bool {
        true
    }

    /// Gets the eye height for water floating calculations
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    pub fn get_eye_height(&self) -> f32 {
        if self.base.vehicle().is_baby() {
            0.76
        } else {
            1.52
        }
    }
}
