//! Horse vehicle component with jump mechanics
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/HorseVehicleComponent.java

use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::data::Effect;

use super::client_vehicle::VehicleComponentBase;
use super::vehicle_component::VehicleComponent;

/// Horse vehicle component handling horse-specific movement
///
/// This extends VehicleComponent with horse-specific jump mechanics
/// and water movement handling.
pub struct HorseVehicleComponent {
    /// Base vehicle component
    base: VehicleComponent,
    /// Horse jump strength attribute
    horse_jump_strength: f32,
    /// Jump boost effect level (0 = no effect, >0 = amplifier + 1)
    effect_jump_boost: i32,
    /// Whether to allow sliding while standing
    allow_stand_sliding: bool,
    /// Whether this is a baby horse
    is_baby: bool,
    /// Whether this is a skeleton horse (affects water slow down)
    is_skeleton_horse: bool,
    /// Whether the horse is standing (rearing up)
    is_standing: bool,
    /// Current yaw for movement calculations
    yaw: f32,
    /// Whether on ground
    on_ground: bool,
}

impl HorseVehicleComponent {
    /// Creates a new horse vehicle component
    ///
    /// # Arguments
    /// * `position` - Initial position
    /// * `width` - Entity width
    /// * `height` - Entity height
    pub fn new(position: Vector3f, width: f64, height: f64) -> Self {
        Self {
            base: VehicleComponent::new(position, width, height, 1.0),
            horse_jump_strength: 0.7, // Not sent by vanilla Java server when spawned
            effect_jump_boost: 0,
            allow_stand_sliding: false,
            is_baby: false,
            is_skeleton_horse: false,
            is_standing: false,
            yaw: 0.0,
            on_ground: false,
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

    /// Sets the horse jump strength attribute
    pub fn set_horse_jump_strength(&mut self, strength: f32) {
        self.horse_jump_strength = strength;
    }

    /// Gets the horse jump strength
    pub fn horse_jump_strength(&self) -> f32 {
        self.horse_jump_strength
    }

    /// Sets whether to allow sliding while standing
    pub fn set_allow_stand_sliding(&mut self, allow: bool) {
        self.allow_stand_sliding = allow;
    }

    /// Sets whether this is a baby horse
    pub fn set_is_baby(&mut self, is_baby: bool) {
        self.is_baby = is_baby;
    }

    /// Sets whether this is a skeleton horse
    pub fn set_is_skeleton_horse(&mut self, is_skeleton: bool) {
        self.is_skeleton_horse = is_skeleton;
    }

    /// Sets whether the horse is standing (rearing)
    pub fn set_is_standing(&mut self, standing: bool) {
        self.is_standing = standing;
    }

    /// Sets the yaw
    pub fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
    }

    /// Sets whether on ground
    pub fn set_on_ground(&mut self, on_ground: bool) {
        self.on_ground = on_ground;
    }

    /// Tick the vehicle component
    pub fn tick_vehicle(&mut self) {
        if !self.is_standing {
            self.allow_stand_sliding = false;
        }
    }

    /// Gets the input vector for horse movement
    ///
    /// # Arguments
    /// * `speed` - Movement speed
    /// * `input` - Raw input (strafe, 0, forward)
    /// * `jump_leap_strength` - Player's jump input (0-100)
    /// * `jump_velocity_multiplier` - Multiplier from blocks (e.g. honey)
    pub fn get_input_vector(
        &mut self,
        speed: f32,
        input: Vector3f,
        jump_leap_strength: f32,
        jump_velocity_multiplier: f32,
    ) -> Vector3f {
        // If standing and not allowed to slide, don't move
        if self.on_ground && jump_leap_strength == 0.0 && self.is_standing && !self.allow_stand_sliding
        {
            return Vector3f::ZERO;
        }

        let mut input_velocity = VehicleComponent::get_input_vector(speed, input, self.yaw);

        // Handle jump
        if self.on_ground && jump_leap_strength > 0.0 {
            let normalized_strength = if jump_leap_strength >= 90.0 {
                1.0
            } else {
                0.4 + 0.4 * jump_leap_strength / 90.0
            };

            let jump_strength = self.horse_jump_strength * jump_velocity_multiplier
                + (self.effect_jump_boost as f32 * 0.1);

            input_velocity = Vector3f::new(input_velocity.x, jump_strength, input_velocity.z);

            // Apply forward boost during jump
            if input.z > 0.0 {
                let yaw_rad = self.yaw.to_radians();
                input_velocity = Vector3f::new(
                    input_velocity.x - 0.4 * yaw_rad.sin() * normalized_strength,
                    input_velocity.y,
                    input_velocity.z + 0.4 * yaw_rad.cos() * normalized_strength,
                );
            }
        }

        input_velocity
    }

    /// Gets water slow down factor
    ///
    /// Skeleton horses swim better than normal horses.
    pub fn get_water_slow_down(&self) -> f32 {
        if self.is_skeleton_horse {
            0.96
        } else {
            VehicleComponent::get_water_slow_down()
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
}

impl VehicleComponentBase for HorseVehicleComponent {
    fn movement_speed(&self) -> f32 {
        self.base.movement_speed()
    }

    /// Matches Java: `HorseVehicleComponent.canFloatWhileRidden()` returns true.
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    fn can_float_while_ridden(&self) -> bool {
        true
    }

    /// Gets the eye height for water floating calculations
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    fn get_eye_height(&self) -> f32 {
        if self.is_baby {
            0.76
        } else {
            1.52
        }
    }

    fn scale(&self) -> f32 {
        self.base.scale()
    }

    fn set_scale(&mut self, scale: f32) {
        self.base.set_scale(scale);
    }

    fn tick(&mut self) {
        self.tick_vehicle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_horse_component_creation() {
        let component = HorseVehicleComponent::new(Vector3f::ZERO, 1.0, 1.6);
        assert_eq!(component.horse_jump_strength(), 0.7);
    }

    #[test]
    fn test_water_slow_down() {
        let mut component = HorseVehicleComponent::new(Vector3f::ZERO, 1.0, 1.6);
        assert_eq!(component.get_water_slow_down(), 0.8);

        component.set_is_skeleton_horse(true);
        assert_eq!(component.get_water_slow_down(), 0.96);
    }

    #[test]
    fn test_jump_boost_effect() {
        let mut component = HorseVehicleComponent::new(Vector3f::ZERO, 1.0, 1.6);

        component.set_effect(Effect::JumpBoost, 1);
        assert_eq!(component.effect_jump_boost, 2);

        component.remove_effect(Effect::JumpBoost);
        assert_eq!(component.effect_jump_boost, 0);
    }

    #[test]
    fn test_eye_height() {
        let mut component = HorseVehicleComponent::new(Vector3f::ZERO, 1.0, 1.6);
        assert_eq!(component.get_eye_height(), 1.52);

        component.set_is_baby(true);
        assert_eq!(component.get_eye_height(), 0.76);
    }
}
