//! Camel vehicle component with dash mechanics
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java

use geyserite_protocol_java::data::Effect;

/// Ticks for standing transition animation
/// Used by is_stationary to determine if camel is in sitting/standing transition
const STANDING_TICKS: i64 = 52;

/// Ticks for dash cooldown
const DASH_TICKS: i32 = 55;

/// Camel vehicle component handling camel-specific movement and dash mechanics
pub struct CamelVehicleComponent {
    /// Horse jump strength (not sent by vanilla Java server when spawned)
    horse_jump_strength: f32,
    /// Last pose tick for sit/stand transitions
    last_pose_tick: i64,
    /// Dash cooldown tick
    dash_tick: i32,
    /// Jump boost effect level
    effect_jump_boost: i32,
    /// Step height for the vehicle
    step_height: f32,
    /// Move speed
    move_speed: f32,
    /// Is baby camel
    is_baby: bool,
    /// Standing flag (for eye height calculation)
    is_standing: bool,
}

impl CamelVehicleComponent {
    /// Creates a new camel vehicle component
    pub fn new(step_height: f32) -> Self {
        Self {
            horse_jump_strength: 0.42, // Not sent by vanilla Java server when spawned
            last_pose_tick: 0,
            dash_tick: 0,
            effect_jump_boost: 0,
            step_height,
            move_speed: 0.1,
            is_baby: false,
            is_standing: false,
        }
    }

    /// Sets the horse jump strength
    pub fn set_horse_jump_strength(&mut self, strength: f32) {
        self.horse_jump_strength = strength;
    }

    /// Sets the last pose tick
    pub fn set_last_pose_tick(&mut self, tick: i64) {
        self.last_pose_tick = tick;
    }

    /// Sets whether this is a baby camel
    pub fn set_is_baby(&mut self, is_baby: bool) {
        self.is_baby = is_baby;
    }

    /// Sets whether the camel is standing
    pub fn set_is_standing(&mut self, is_standing: bool) {
        self.is_standing = is_standing;
    }

    /// Starts the dash cooldown
    ///
    /// tickVehicle is only called while the vehicle is mounted. Use session ticks to keep
    /// track of time instead of counting down.
    pub fn start_dash_cooldown(&mut self, session_ticks: i32) {
        self.dash_tick = session_ticks + DASH_TICKS;
    }

    /// Ticks the vehicle
    pub fn tick_vehicle(&mut self, session_ticks: i32, _world_ticks: i64) {
        // Handle dash cooldown
        if self.dash_tick != 0 {
            if session_ticks > self.dash_tick {
                // TODO: vehicle.setFlag(EntityFlag.HAS_DASH_COOLDOWN, false)
                self.dash_tick = 0;
            } else {
                // TODO: vehicle.setFlag(EntityFlag.HAS_DASH_COOLDOWN, true)
            }
        }

        // TODO: vehicle.setFlag(EntityFlag.CAN_DASH, vehicle.getFlag(EntityFlag.SADDLED) && !isStationary())
        // TODO: vehicle.updateBedrockMetadata()
        // TODO: super.tickVehicle()
    }

    /// Called when dismounting
    pub fn on_dismount(&mut self) {
        // Prevent camel from getting stuck in dash animation
        // TODO: vehicle.setFlag(EntityFlag.HAS_DASH_COOLDOWN, false)
        // TODO: vehicle.updateBedrockMetadata()
        // TODO: super.onDismount()
    }

    /// Checks if the camel is sitting or transitioning to standing pose
    /// TODO: Call from tick_vehicle when fully implemented
    #[allow(dead_code)]
    fn is_stationary(&self, world_ticks: i64) -> bool {
        // Java checks if sitting using lastPoseTick
        self.last_pose_tick < 0 || world_ticks < self.last_pose_tick + STANDING_TICKS
    }

    /// Get the step height
    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    /// Get the move speed
    pub fn move_speed(&self) -> f32 {
        self.move_speed
    }

    /// Sets entity effect
    pub fn set_effect(&mut self, effect: Effect, effect_amplifier: i32) {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = effect_amplifier + 1;
        }
        // TODO: else super.setEffect(effect, effectAmplifier)
    }

    /// Removes entity effect
    pub fn remove_effect(&mut self, effect: Effect) {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = 0;
        }
        // TODO: else super.removeEffect(effect)
    }

    /// Returns true to allow camels to float on water
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    pub fn can_float_while_ridden(&self) -> bool {
        true
    }

    /// Gets the eye height for water floating calculations
    ///
    /// Added in upstream c1974f029 to fix client vehicles floating on water
    /// Camel eye height varies based on standing/sitting and baby/adult status.
    pub fn get_eye_height(&self) -> f32 {
        if self.is_standing {
            if self.is_baby {
                1.02375
            } else {
                2.275
            }
        } else {
            if self.is_baby {
                0.38025
            } else {
                0.845
            }
        }
    }
}
