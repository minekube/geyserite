//! Preferences cache for client settings and preferences
//!
//! Ported from: org/geysermc/geyser/session/cache/PreferencesCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/PreferencesCache.java

/// Cooldown display type
///
/// Renamed from TITLE/ACTIONBAR to CROSSHAIR/HOTBAR in Geyser config version 7
/// (GeyserMC/Geyser@850d4deed) to match the in-game settings labels; the
/// underlying display behavior for each variant is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CooldownType {
    /// Show cooldown as title/crosshair indicator
    #[default]
    Crosshair,
    /// Show cooldown in the hotbar/action bar
    Hotbar,
    /// Disabled
    Disabled,
}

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
    /// Create a new preferences cache with default settings
    pub fn new() -> Self {
        Self {
            prefers_show_coordinates: true, // Always true on join
            allow_show_coordinates: true,
            prefers_custom_skulls: true,
            max_custom_skulls: 128, // Default from Geyser config
            cooldown_preference: CooldownType::Crosshair,
            advanced_tooltips: false,
        }
    }

    /// Create with config settings
    pub fn with_config(max_custom_skulls: i32, cooldown_type: CooldownType) -> Self {
        Self {
            prefers_show_coordinates: true,
            allow_show_coordinates: true,
            prefers_custom_skulls: max_custom_skulls != 0,
            max_custom_skulls,
            cooldown_preference: cooldown_type,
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

impl Default for PreferencesCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preferences_cache() {
        let mut cache = PreferencesCache::new();

        assert!(cache.prefers_show_coordinates());
        assert!(cache.show_custom_skulls());
        assert_eq!(cache.cooldown_preference(), CooldownType::Crosshair);

        cache.set_prefers_show_coordinates(false);
        assert!(!cache.prefers_show_coordinates());

        cache.set_prefers_custom_skulls(false);
        assert!(!cache.show_custom_skulls());
    }

    #[test]
    fn test_config_settings() {
        // With custom skulls disabled
        let cache = PreferencesCache::with_config(0, CooldownType::Disabled);
        assert!(!cache.show_custom_skulls());
        assert_eq!(cache.cooldown_preference(), CooldownType::Disabled);
    }
}
