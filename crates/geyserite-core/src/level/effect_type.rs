//! Effect type mappings for particles
//!
//! Ported from: org/geysermc/geyser/level/EffectType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/EffectType.java
//!
//! Added in upstream commit 34ed7675d to fix effect particles showing on entities.

use geyserite_protocol_java::data::Effect;

/// Effect type with Bedrock ID and color mappings
///
/// Maps Java effects to their Bedrock IDs and particle colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectType {
    None,
    Speed,
    Slowness,
    Haste,
    MiningFatigue,
    Strength,
    InstantHealth,
    InstantDamage,
    JumpBoost,
    Nausea,
    Regeneration,
    Resistance,
    FireResistance,
    WaterBreathing,
    Invisibility,
    Blindness,
    NightVision,
    Hunger,
    Weakness,
    Poison,
    Wither,
    HealthBoost,
    Absorption,
    Saturation,
    Levitation,
    FatalPoison, // Bedrock-exclusive
    ConduitPower,
    SlowFalling,
    BadOmen,
    HeroOfTheVillage,
    Darkness,
    TrialOmen,
    WindCharged,
    Weaving,
    Oozing,
    Infested,
    RaidOmen,
    BreathOfTheNautilus,
    Freezing,
    // Java-exclusive effects
    Glowing,
    Luck,
    BadLuck,
    DolphinsGrace,
}

impl EffectType {
    /// Get the Bedrock effect ID
    pub fn bedrock_id(self) -> i32 {
        match self {
            EffectType::None => 0,
            EffectType::Speed => 1,
            EffectType::Slowness => 2,
            EffectType::Haste => 3,
            EffectType::MiningFatigue => 4,
            EffectType::Strength => 5,
            EffectType::InstantHealth => 6,
            EffectType::InstantDamage => 7,
            EffectType::JumpBoost => 8,
            EffectType::Nausea => 9,
            EffectType::Regeneration => 10,
            EffectType::Resistance => 11,
            EffectType::FireResistance => 12,
            EffectType::WaterBreathing => 13,
            EffectType::Invisibility => 14,
            EffectType::Blindness => 15,
            EffectType::NightVision => 16,
            EffectType::Hunger => 17,
            EffectType::Weakness => 18,
            EffectType::Poison => 19,
            EffectType::Wither => 20,
            EffectType::HealthBoost => 21,
            EffectType::Absorption => 22,
            EffectType::Saturation => 23,
            EffectType::Levitation => 24,
            EffectType::FatalPoison => 25,
            EffectType::ConduitPower => 26,
            EffectType::SlowFalling => 27,
            EffectType::BadOmen => 28,
            EffectType::HeroOfTheVillage => 29,
            EffectType::Darkness => 30,
            EffectType::TrialOmen => 31,
            EffectType::WindCharged => 32,
            EffectType::Weaving => 33,
            EffectType::Oozing => 34,
            EffectType::Infested => 35,
            EffectType::RaidOmen => 36,
            EffectType::BreathOfTheNautilus => 37,
            EffectType::Freezing => 38,
            // Java-exclusive effects have no Bedrock equivalent
            EffectType::Glowing | EffectType::Luck | EffectType::BadLuck | EffectType::DolphinsGrace => 0,
        }
    }

    /// Get the particle color for this effect (RGB)
    pub fn color(self) -> i32 {
        match self {
            EffectType::None => 0x000000,
            EffectType::Speed => 0x33EBFF,
            EffectType::Slowness => 0x8BAFE0,
            EffectType::Haste => 0xD9C043,
            EffectType::MiningFatigue => 0x4A4217,
            EffectType::Strength => 0xFFC700,
            EffectType::InstantHealth => 0xF82423,
            EffectType::InstantDamage => 0xA9656A,
            EffectType::JumpBoost => 0xFDFF84,
            EffectType::Nausea => 0x551D4A,
            EffectType::Regeneration => 0xCD5CAB,
            EffectType::Resistance => 0x9146F0,
            EffectType::FireResistance => 0xFF9900,
            EffectType::WaterBreathing => 0x98DAC0,
            EffectType::Invisibility => 0xF6F6F6,
            EffectType::Blindness => 0x1F1F23,
            EffectType::NightVision => 0xC2FF66,
            EffectType::Hunger => 0x587653,
            EffectType::Weakness => 0x484D48,
            EffectType::Poison => 0x87A363,
            EffectType::Wither => 0x736156,
            EffectType::HealthBoost => 0xF87D23,
            EffectType::Absorption => 0x2552A5,
            EffectType::Saturation => 0xF82423,
            EffectType::Levitation => 0xCEFFFF,
            EffectType::FatalPoison => 0x4E9331,
            EffectType::ConduitPower => 0x1DC2D1,
            EffectType::SlowFalling => 0xF3CFB9,
            EffectType::BadOmen => 0x0B6138,
            EffectType::HeroOfTheVillage => 0x44FF44,
            EffectType::Darkness => 0x292721,
            EffectType::TrialOmen => 0x16A6A6,
            EffectType::WindCharged => 0xBDC9FF,
            EffectType::Weaving => 0x78695A,
            EffectType::Oozing => 0x99FFA3,
            EffectType::Infested => 0x8C9B8C,
            EffectType::RaidOmen => 0xDE4058,
            EffectType::BreathOfTheNautilus => 0x00FFEE,
            EffectType::Freezing => 0x9EEEEE,
            // Java-exclusive effects
            EffectType::Glowing => 0x94A061,
            EffectType::Luck => 0x59C106,
            EffectType::BadLuck => 0xC0A44D,
            EffectType::DolphinsGrace => 0x88A3BE,
        }
    }

    /// Get the corresponding Java effect (if any)
    pub fn java_effect(self) -> Option<Effect> {
        match self {
            EffectType::None | EffectType::FatalPoison => None,
            EffectType::Speed => Some(Effect::Speed),
            EffectType::Slowness => Some(Effect::Slowness),
            EffectType::Haste => Some(Effect::Haste),
            EffectType::MiningFatigue => Some(Effect::MiningFatigue),
            EffectType::Strength => Some(Effect::Strength),
            EffectType::InstantHealth => Some(Effect::InstantHealth),
            EffectType::InstantDamage => Some(Effect::InstantDamage),
            EffectType::JumpBoost => Some(Effect::JumpBoost),
            EffectType::Nausea => Some(Effect::Nausea),
            EffectType::Regeneration => Some(Effect::Regeneration),
            EffectType::Resistance => Some(Effect::Resistance),
            EffectType::FireResistance => Some(Effect::FireResistance),
            EffectType::WaterBreathing => Some(Effect::WaterBreathing),
            EffectType::Invisibility => Some(Effect::Invisibility),
            EffectType::Blindness => Some(Effect::Blindness),
            EffectType::NightVision => Some(Effect::NightVision),
            EffectType::Hunger => Some(Effect::Hunger),
            EffectType::Weakness => Some(Effect::Weakness),
            EffectType::Poison => Some(Effect::Poison),
            EffectType::Wither => Some(Effect::Wither),
            EffectType::HealthBoost => Some(Effect::HealthBoost),
            EffectType::Absorption => Some(Effect::Absorption),
            EffectType::Saturation => Some(Effect::Saturation),
            EffectType::Levitation => Some(Effect::Levitation),
            EffectType::ConduitPower => Some(Effect::ConduitPower),
            EffectType::SlowFalling => Some(Effect::SlowFalling),
            EffectType::BadOmen => Some(Effect::BadOmen),
            EffectType::HeroOfTheVillage => Some(Effect::HeroOfTheVillage),
            EffectType::Darkness => Some(Effect::Darkness),
            EffectType::TrialOmen => Some(Effect::TrialOmen),
            EffectType::WindCharged => Some(Effect::WindCharged),
            EffectType::Weaving => Some(Effect::Weaving),
            EffectType::Oozing => Some(Effect::Oozing),
            EffectType::Infested => Some(Effect::Infested),
            EffectType::RaidOmen => Some(Effect::RaidOmen),
            EffectType::BreathOfTheNautilus => Some(Effect::BreathOfTheNautilus),
            EffectType::Freezing => Some(Effect::Freezing),
            EffectType::Glowing => Some(Effect::Glowing),
            EffectType::Luck => Some(Effect::Luck),
            EffectType::BadLuck => Some(Effect::Unluck),
            EffectType::DolphinsGrace => Some(Effect::DolphinsGrace),
        }
    }

    /// Convert from Java Effect
    pub fn from_java_effect(effect: Effect) -> Self {
        match effect {
            Effect::Speed => EffectType::Speed,
            Effect::Slowness => EffectType::Slowness,
            Effect::Haste => EffectType::Haste,
            Effect::MiningFatigue => EffectType::MiningFatigue,
            Effect::Strength => EffectType::Strength,
            Effect::InstantHealth => EffectType::InstantHealth,
            Effect::InstantDamage => EffectType::InstantDamage,
            Effect::JumpBoost => EffectType::JumpBoost,
            Effect::Nausea => EffectType::Nausea,
            Effect::Regeneration => EffectType::Regeneration,
            Effect::Resistance => EffectType::Resistance,
            Effect::FireResistance => EffectType::FireResistance,
            Effect::WaterBreathing => EffectType::WaterBreathing,
            Effect::Invisibility => EffectType::Invisibility,
            Effect::Blindness => EffectType::Blindness,
            Effect::NightVision => EffectType::NightVision,
            Effect::Hunger => EffectType::Hunger,
            Effect::Weakness => EffectType::Weakness,
            Effect::Poison => EffectType::Poison,
            Effect::Wither => EffectType::Wither,
            Effect::HealthBoost => EffectType::HealthBoost,
            Effect::Absorption => EffectType::Absorption,
            Effect::Saturation => EffectType::Saturation,
            Effect::Levitation => EffectType::Levitation,
            Effect::ConduitPower => EffectType::ConduitPower,
            Effect::SlowFalling => EffectType::SlowFalling,
            Effect::BadOmen => EffectType::BadOmen,
            Effect::HeroOfTheVillage => EffectType::HeroOfTheVillage,
            Effect::Darkness => EffectType::Darkness,
            Effect::TrialOmen => EffectType::TrialOmen,
            Effect::WindCharged => EffectType::WindCharged,
            Effect::Weaving => EffectType::Weaving,
            Effect::Oozing => EffectType::Oozing,
            Effect::Infested => EffectType::Infested,
            Effect::RaidOmen => EffectType::RaidOmen,
            Effect::BreathOfTheNautilus => EffectType::BreathOfTheNautilus,
            Effect::Freezing => EffectType::Freezing,
            Effect::Glowing => EffectType::Glowing,
            Effect::Luck => EffectType::Luck,
            Effect::Unluck => EffectType::BadLuck,
            Effect::DolphinsGrace => EffectType::DolphinsGrace,
        }
    }

    /// Convert from particle color (ignores alpha channel)
    pub fn from_color(color: i32) -> Self {
        let color = color & 0xFFFFFF; // Ignore alpha channel

        // Check each effect type's color
        for effect_type in [
            EffectType::Speed,
            EffectType::Slowness,
            EffectType::Haste,
            EffectType::MiningFatigue,
            EffectType::Strength,
            EffectType::InstantHealth,
            EffectType::InstantDamage,
            EffectType::JumpBoost,
            EffectType::Nausea,
            EffectType::Regeneration,
            EffectType::Resistance,
            EffectType::FireResistance,
            EffectType::WaterBreathing,
            EffectType::Invisibility,
            EffectType::Blindness,
            EffectType::NightVision,
            EffectType::Hunger,
            EffectType::Weakness,
            EffectType::Poison,
            EffectType::Wither,
            EffectType::HealthBoost,
            EffectType::Absorption,
            EffectType::Saturation,
            EffectType::Levitation,
            EffectType::FatalPoison,
            EffectType::ConduitPower,
            EffectType::SlowFalling,
            EffectType::BadOmen,
            EffectType::HeroOfTheVillage,
            EffectType::Darkness,
            EffectType::TrialOmen,
            EffectType::WindCharged,
            EffectType::Weaving,
            EffectType::Oozing,
            EffectType::Infested,
            EffectType::RaidOmen,
            EffectType::BreathOfTheNautilus,
            EffectType::Freezing,
            EffectType::Glowing,
            EffectType::Luck,
            EffectType::BadLuck,
            EffectType::DolphinsGrace,
        ] {
            if effect_type.color() == color {
                return effect_type;
            }
        }

        EffectType::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_effect() {
        assert_eq!(EffectType::from_java_effect(Effect::Speed), EffectType::Speed);
        assert_eq!(EffectType::from_java_effect(Effect::Unluck), EffectType::BadLuck);
    }

    #[test]
    fn test_bedrock_id() {
        assert_eq!(EffectType::Speed.bedrock_id(), 1);
        assert_eq!(EffectType::ConduitPower.bedrock_id(), 26);
        assert_eq!(EffectType::Glowing.bedrock_id(), 0); // Java-exclusive
    }

    #[test]
    fn test_from_color() {
        assert_eq!(EffectType::from_color(0x33EBFF), EffectType::Speed);
        assert_eq!(EffectType::from_color(0xFF33EBFFu32 as i32), EffectType::Speed); // With alpha
        assert_eq!(EffectType::from_color(0x123456), EffectType::None); // Unknown
    }
}
