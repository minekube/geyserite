//! What the player chose in the settings
//!
//! Ported from: org/geysermc/geyser/session/cache/PreferencesCache.java

pub use crate::config::CooldownType;
use crate::config::GameplayConfig;

#[derive(Debug)]
pub struct PreferencesCache {
    /// Neither the client nor the server stores this, so it's true whenever a player joins
    pub prefers_show_coordinates: bool,
    /// Whether the server and the config let the player choose
    pub allow_show_coordinates: bool,
    pub prefers_custom_skulls: bool,
    pub cooldown_preference: CooldownType,
    show_coordinates: bool,
    cooldown_type: CooldownType,
    max_custom_skulls: i32,
}

impl PreferencesCache {
    pub fn new(config: &GameplayConfig) -> Self {
        Self {
            prefers_show_coordinates: true,
            allow_show_coordinates: false,
            prefers_custom_skulls: config.max_visible_custom_skulls != 0,
            cooldown_preference: config.cooldown_type,
            show_coordinates: config.show_coordinates,
            cooldown_type: config.cooldown_type,
            max_custom_skulls: config.max_visible_custom_skulls,
        }
    }

    /// Returns whether the coordinates are shown from now on
    pub fn update_show_coordinates(&mut self, reduced_debug_info: bool) -> bool {
        self.allow_show_coordinates = !reduced_debug_info && self.show_coordinates;
        self.shows_coordinates()
    }

    /// Whether the player sees coordinates, no matter where
    pub fn shows_coordinates(&self) -> bool {
        self.allow_show_coordinates && self.prefers_show_coordinates
    }

    /// Whether the config shows the attack cooldown at all
    pub fn has_cooldown(&self) -> bool {
        self.cooldown_type != CooldownType::Disabled
    }

    pub fn has_custom_skulls(&self) -> bool {
        self.max_custom_skulls != 0
    }

    pub fn show_custom_skulls(&self) -> bool {
        self.prefers_custom_skulls && self.has_custom_skulls()
    }
}
