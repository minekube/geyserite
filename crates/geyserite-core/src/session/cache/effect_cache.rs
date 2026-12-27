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

use std::collections::BTreeSet;

use geyserite_protocol_java::data::Effect;

/// Cache for tracking potion effects on the player entity
///
/// This cache is used to:
/// 1. Track which effects are currently active (for ADD vs MODIFY distinction)
/// 2. Track specific effect amplifiers that affect game mechanics
#[derive(Debug, Default)]
pub struct EntityEffectCache {
    /// Set of all active effects - used to determine ADD vs MODIFY. Java also keeps them in the order of the enum.
    entity_effects: BTreeSet<Effect>,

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
    pub fn entity_effects(&self) -> &BTreeSet<Effect> {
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

    /// Forgets all effects, as the server sends them again after a dimension switch
    pub fn reset_effects(&mut self) {
        *self = Self::default();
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
    fn effects_are_in_the_order_of_java() {
        let mut cache = EntityEffectCache::new();
        let effects =
            [Effect::Speed, Effect::Haste, Effect::JumpBoost, Effect::NightVision, Effect::Luck, Effect::Freezing];
        effects.iter().rev().for_each(|&effect| cache.set_effect(effect, 0));
        assert_eq!(cache.entity_effects().iter().copied().collect::<Vec<_>>(), effects);
    }

    #[test]
    fn a_dimension_switch_resets_everything() {
        let mut cache = EntityEffectCache::new();

        cache.set_effect(Effect::Speed, 0);
        cache.set_effect(Effect::Haste, 1);
        cache.set_effect(Effect::JumpBoost, 2);

        assert_eq!(cache.entity_effects().len(), 3);

        cache.set_effect(Effect::MiningFatigue, 0);
        cache.set_effect(Effect::ConduitPower, 0);
        cache.reset_effects();

        assert_eq!(cache.entity_effects().len(), 0);
        let powers = [cache.conduit_power(), cache.haste(), cache.mining_fatigue(), cache.jump_power()];
        assert_eq!(powers, [0; 4]);
    }
}
