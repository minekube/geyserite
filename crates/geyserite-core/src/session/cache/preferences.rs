//! Preferences cache for client settings and preferences
//!
//! Ported from: org/geysermc/geyser/session/cache/PreferencesCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/PreferencesCache.java

pub use crate::config::CooldownType;
use crate::config::GameplayConfig;

/// Client preferences cache
///
/// Stores user preferences for various visual and gameplay options.
#[derive(Debug)]
pub struct PreferencesCache {
    /// True if the client prefers being shown their coordinates
    prefers_show_coordinates: bool,

    /// If the client's preference will be respected (depends on server settings)
    allow_show_coordinates: bool,

    /// If the session wants custom skulls to be shown
    prefers_custom_skulls: bool,

    /// Max visible custom skulls from config
    max_custom_skulls: i32,

    /// Which CooldownType the client prefers
    cooldown_preference: CooldownType,

    /// If advanced item tooltips (F3+H on Java) should be shown
    advanced_tooltips: bool,
}

impl PreferencesCache {
    /// The coordinates are allowed as soon as the server said that it doesn't forbid them
    pub fn new(config: &GameplayConfig) -> Self {
        Self {
            prefers_show_coordinates: true,
            allow_show_coordinates: false,
            prefers_custom_skulls: config.max_visible_custom_skulls != 0,
            max_custom_skulls: config.max_visible_custom_skulls,
            cooldown_preference: config.cooldown_type,
            advanced_tooltips: false,
        }
    }

    /// Check if coordinates should be shown
    pub fn prefers_show_coordinates(&self) -> bool {
        self.prefers_show_coordinates
    }

    /// Set coordinate preference
    pub fn set_prefers_show_coordinates(&mut self, prefers: bool) {
        self.prefers_show_coordinates = prefers;
    }

    /// Check if coordinates are allowed (by server)
    pub fn allow_show_coordinates(&self) -> bool {
        self.allow_show_coordinates
    }

    /// Set if coordinates are allowed
    pub fn set_allow_show_coordinates(&mut self, allow: bool) {
        self.allow_show_coordinates = allow;
    }

    /// Check if custom skulls should be shown
    ///
    /// Returns true if user prefers them AND config allows them
    pub fn show_custom_skulls(&self) -> bool {
        self.prefers_custom_skulls && self.max_custom_skulls != 0
    }

    /// Get the raw preference for custom skulls
    pub fn prefers_custom_skulls(&self) -> bool {
        self.prefers_custom_skulls
    }

    /// Set custom skull preference
    pub fn set_prefers_custom_skulls(&mut self, prefers: bool) {
        self.prefers_custom_skulls = prefers;
    }

    /// Get max custom skulls from config
    pub fn max_custom_skulls(&self) -> i32 {
        self.max_custom_skulls
    }

    /// Get cooldown display preference
    pub fn cooldown_preference(&self) -> CooldownType {
        self.cooldown_preference
    }

    /// Set cooldown display preference
    pub fn set_cooldown_preference(&mut self, pref: CooldownType) {
        self.cooldown_preference = pref;
    }

    /// Get advanced tooltips setting (F3+H on Java)
    pub fn advanced_tooltips(&self) -> bool {
        self.advanced_tooltips
    }

    /// Set advanced tooltips setting
    pub fn set_advanced_tooltips(&mut self, enabled: bool) {
        self.advanced_tooltips = enabled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skulls_are_only_shown_if_the_player_and_the_config_want_them() {
        let mut config = GameplayConfig { max_visible_custom_skulls: 5, ..Default::default() };
        let mut cache = PreferencesCache::new(&config);
        assert!(cache.show_custom_skulls());
        cache.set_prefers_custom_skulls(false);
        assert!(!cache.show_custom_skulls());

        config.max_visible_custom_skulls = 0;
        let mut cache = PreferencesCache::new(&config);
        cache.set_prefers_custom_skulls(true);
        assert!(!cache.show_custom_skulls());
    }
}
