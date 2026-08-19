//! Camel vehicle component with dash mechanics
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/CamelVehicleComponent.java

use bedrock_protocol_rs::types::{EntityDataMap, EntityFlag};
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
    ///
    /// Returns a result struct containing the flag updates that should be applied
    /// to the vehicle entity's metadata. The caller is responsible for:
    /// 1. Applying the flag updates via `apply_flags_to_metadata`
    /// 2. Calling `update_bedrock_metadata()` on the vehicle entity
    /// 3. Calling the base vehicle component's tick_vehicle() if needed
    pub fn tick_vehicle(
        &mut self,
        session_ticks: i32,
        world_ticks: i64,
        is_saddled: bool,
    ) -> CamelTickResult {
        // Handle dash cooldown
        let has_dash_cooldown = if self.dash_tick != 0 {
            if session_ticks > self.dash_tick {
                self.dash_tick = 0;
                false
            } else {
                true
            }
        } else {
            false
        };

        // Can dash if saddled and not stationary (sitting/standing transition)
        let can_dash = is_saddled && !self.is_stationary(world_ticks);

        CamelTickResult {
            has_dash_cooldown,
            can_dash,
            needs_metadata_update: true,
        }
    }

    /// Called when dismounting
    ///
    /// Returns a result struct containing the flag updates that should be applied.
    /// The caller is responsible for:
    /// 1. Applying the flag updates via `apply_flags_to_metadata`
    /// 2. Calling `update_bedrock_metadata()` on the vehicle entity
    /// 3. Calling the base vehicle component's on_dismount() if needed
    pub fn on_dismount(&mut self) -> CamelDismountResult {
        // Prevent camel from getting stuck in dash animation
        CamelDismountResult {
            has_dash_cooldown: false,
            needs_metadata_update: true,
        }
    }

    /// Checks if the camel is sitting or transitioning to standing pose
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
    ///
    /// Returns true if the camel component handled this effect,
    /// false if the caller should delegate to the base vehicle component.
    pub fn set_effect(&mut self, effect: Effect, effect_amplifier: i32) -> bool {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = effect_amplifier + 1;
            true
        } else {
            // Delegate to base vehicle component
            false
        }
    }

    /// Removes entity effect
    ///
    /// Returns true if the camel component handled this effect,
    /// false if the caller should delegate to the base vehicle component.
    pub fn remove_effect(&mut self, effect: Effect) -> bool {
        if effect == Effect::JumpBoost {
            self.effect_jump_boost = 0;
            true
        } else {
            // Delegate to base vehicle component
            false
        }
    }

    /// Matches Java: `CamelVehicleComponent.canFloatWhileRidden()` returns true.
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

    /// Apply flag updates from tick_vehicle to an entity data map
    pub fn apply_tick_flags_to_metadata(metadata: &mut EntityDataMap, result: &CamelTickResult) {
        metadata.set_flag(EntityFlag::HasDashCooldown, result.has_dash_cooldown);
        metadata.set_flag(EntityFlag::CanDash, result.can_dash);
    }

    /// Apply flag updates from on_dismount to an entity data map
    pub fn apply_dismount_flags_to_metadata(
        metadata: &mut EntityDataMap,
        result: &CamelDismountResult,
    ) {
        metadata.set_flag(EntityFlag::HasDashCooldown, result.has_dash_cooldown);
    }
}

/// Result of a camel vehicle tick
pub struct CamelTickResult {
    /// Whether the dash cooldown flag should be set
    pub has_dash_cooldown: bool,
    /// Whether the camel can dash (saddled and not stationary)
    pub can_dash: bool,
    /// Whether metadata needs to be sent to the client
    pub needs_metadata_update: bool,
}

/// Result of a camel dismount
pub struct CamelDismountResult {
    /// Whether the dash cooldown flag should be set (always false on dismount)
    pub has_dash_cooldown: bool,
    /// Whether metadata needs to be sent to the client
    pub needs_metadata_update: bool,
}
