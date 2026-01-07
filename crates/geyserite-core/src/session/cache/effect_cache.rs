//! Entity effect cache
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityEffectCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityEffectCache.java
//!
//! Tracks potion effects applied to the player entity.
//! Used to:
//! - Determine ADD vs MODIFY event for MobEffectPacket
//! - Track mining speed modifiers (haste, mining fatigue, conduit power)
//! - Track jump boost for jump velocity calculations

use std::collections::HashSet;

use geyserite_protocol_java::data::Effect;

/// Cache for tracking potion effects on the player entity
///
/// This cache is used to:
/// 1. Track which effects are currently active (for ADD vs MODIFY distinction)
/// 2. Track specific effect amplifiers that affect game mechanics
#[derive(Debug, Default)]
pub struct EntityEffectCache {
    /// Set of all active effects - used to determine ADD vs MODIFY
    entity_effects: HashSet<Effect>,

    /// Mining speed modifiers (amplifier + 1, so 0 means no effect)
    conduit_power: i32,
    haste: i32,
    mining_fatigue: i32,

    /// Jump boost amplifier (amplifier + 1, so 0 means no effect)
    jump_power: i32,
}

impl EntityEffectCache {
    /// Create a new empty effect cache
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if an effect is currently active
    pub fn has_effect(&self, effect: Effect) -> bool {
        self.entity_effects.contains(&effect)
    }

    /// Get all active effects
    pub fn entity_effects(&self) -> &HashSet<Effect> {
        &self.entity_effects
    }

    /// Set/update an effect with its amplifier
    ///
    /// The amplifier is stored as (amplifier + 1) so that 0 indicates no effect.
    pub fn set_effect(&mut self, effect: Effect, amplifier: i32) {
        match effect {
            Effect::ConduitPower => self.conduit_power = amplifier + 1,
            Effect::Haste => self.haste = amplifier + 1,
            Effect::MiningFatigue => self.mining_fatigue = amplifier + 1,
            Effect::JumpBoost => self.jump_power = amplifier + 1,
            _ => {}
        }
        self.entity_effects.insert(effect);
    }

    /// Remove an effect
    pub fn remove_effect(&mut self, effect: Effect) {
        match effect {
            Effect::ConduitPower => self.conduit_power = 0,
            Effect::Haste => self.haste = 0,
            Effect::MiningFatigue => self.mining_fatigue = 0,
            Effect::JumpBoost => self.jump_power = 0,
            _ => {}
        }
        self.entity_effects.remove(&effect);
    }

    /// Clear all effects (used on dimension switch)
    pub fn clear(&mut self) {
        self.entity_effects.clear();
        self.conduit_power = 0;
        self.haste = 0;
        self.mining_fatigue = 0;
        self.jump_power = 0;
    }

    /// Get conduit power level (0 = no effect, 1+ = amplifier + 1)
    pub fn conduit_power(&self) -> i32 {
        self.conduit_power
    }

    /// Get haste level (0 = no effect, 1+ = amplifier + 1)
    pub fn haste(&self) -> i32 {
        self.haste
    }

    /// Get mining fatigue level (0 = no effect, 1+ = amplifier + 1)
    pub fn mining_fatigue(&self) -> i32 {
        self.mining_fatigue
    }

    /// Get jump power level (0 = no effect, 1+ = amplifier + 1)
    pub fn jump_power(&self) -> i32 {
        self.jump_power
    }

    /// Calculate mining speed modifier based on active effects
    ///
    /// Returns the combined effect on mining speed from haste, mining fatigue,
    /// and conduit power.
    pub fn mining_speed_modifier(&self) -> f32 {
        let mut modifier = 1.0f32;

        // Haste increases mining speed by 20% per level
        if self.haste > 0 {
            modifier *= 1.0 + 0.2 * self.haste as f32;
        }

        // Conduit power also increases mining speed (like haste)
        if self.conduit_power > 0 {
            modifier *= 1.0 + 0.2 * self.conduit_power as f32;
        }

        // Mining fatigue decreases mining speed significantly
        if self.mining_fatigue > 0 {
            // Level 1: 70% slower, Level 2+: 91% slower per level
            let fatigue_factor = match self.mining_fatigue {
                1 => 0.3,
                2 => 0.09,
                3 => 0.0027,
                _ => 0.00081, // Level 4+
            };
            modifier *= fatigue_factor;
        }

        modifier
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_cache_empty() {
        let cache = EntityEffectCache::new();
        assert!(!cache.has_effect(Effect::Speed));
        assert_eq!(cache.haste(), 0);
        assert_eq!(cache.mining_fatigue(), 0);
    }

    #[test]
    fn test_set_and_has_effect() {
        let mut cache = EntityEffectCache::new();

        cache.set_effect(Effect::Speed, 0);
        assert!(cache.has_effect(Effect::Speed));

        cache.set_effect(Effect::Haste, 1);
        assert!(cache.has_effect(Effect::Haste));
        assert_eq!(cache.haste(), 2); // amplifier + 1
    }

    #[test]
    fn test_remove_effect() {
        let mut cache = EntityEffectCache::new();

        cache.set_effect(Effect::Haste, 2);
        assert!(cache.has_effect(Effect::Haste));
        assert_eq!(cache.haste(), 3);

        cache.remove_effect(Effect::Haste);
        assert!(!cache.has_effect(Effect::Haste));
        assert_eq!(cache.haste(), 0);
    }

    #[test]
    fn test_clear() {
        let mut cache = EntityEffectCache::new();

        cache.set_effect(Effect::Speed, 0);
        cache.set_effect(Effect::Haste, 1);
        cache.set_effect(Effect::JumpBoost, 2);

        assert_eq!(cache.entity_effects().len(), 3);

        cache.clear();

        assert_eq!(cache.entity_effects().len(), 0);
        assert_eq!(cache.haste(), 0);
        assert_eq!(cache.jump_power(), 0);
    }
}
