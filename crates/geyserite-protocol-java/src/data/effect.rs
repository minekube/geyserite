//! Mob effect types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/Effect.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/Effect.java

/// Mob effect types in Java Edition
///
/// The ordinal value corresponds to the protocol ID minus one
/// (e.g., SPEED has ordinal 0 but protocol ID 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Effect {
    Speed = 0,
    Slowness = 1,
    Haste = 2,
    MiningFatigue = 3,
    Strength = 4,
    InstantHealth = 5,
    InstantDamage = 6,
    JumpBoost = 7,
    Nausea = 8,
    Regeneration = 9,
    Resistance = 10,
    FireResistance = 11,
    WaterBreathing = 12,
    Invisibility = 13,
    Blindness = 14,
    NightVision = 15,
    Hunger = 16,
    Weakness = 17,
    Poison = 18,
    Wither = 19,
    HealthBoost = 20,
    Absorption = 21,
    Saturation = 22,
    Glowing = 23,
    Levitation = 24,
    Luck = 25,
    Unluck = 26,
    SlowFalling = 27,
    ConduitPower = 28,
    DolphinsGrace = 29,
    BadOmen = 30,
    HeroOfTheVillage = 31,
    Darkness = 32,
    TrialOmen = 33,
    RaidOmen = 34,
    WindCharged = 35,
    Weaving = 36,
    Oozing = 37,
    Infested = 38,
    BreathOfTheNautilus = 39,
}

/// All effect values as a static array (equivalent to Java's Effect.VALUES)
pub static VALUES: &[Effect] = &[
    Effect::Speed,
    Effect::Slowness,
    Effect::Haste,
    Effect::MiningFatigue,
    Effect::Strength,
    Effect::InstantHealth,
    Effect::InstantDamage,
    Effect::JumpBoost,
    Effect::Nausea,
    Effect::Regeneration,
    Effect::Resistance,
    Effect::FireResistance,
    Effect::WaterBreathing,
    Effect::Invisibility,
    Effect::Blindness,
    Effect::NightVision,
    Effect::Hunger,
    Effect::Weakness,
    Effect::Poison,
    Effect::Wither,
    Effect::HealthBoost,
    Effect::Absorption,
    Effect::Saturation,
    Effect::Glowing,
    Effect::Levitation,
    Effect::Luck,
    Effect::Unluck,
    Effect::SlowFalling,
    Effect::ConduitPower,
    Effect::DolphinsGrace,
    Effect::BadOmen,
    Effect::HeroOfTheVillage,
    Effect::Darkness,
    Effect::TrialOmen,
    Effect::RaidOmen,
    Effect::WindCharged,
    Effect::Weaving,
    Effect::Oozing,
    Effect::Infested,
    Effect::BreathOfTheNautilus,
];

impl Effect {
    /// Get all effect values (equivalent to Java's Effect.values())
    pub fn values() -> &'static [Effect] {
        VALUES
    }

    /// Get the name of this effect in lowercase (for identifiers)
    pub fn name(self) -> &'static str {
        match self {
            Effect::Speed => "speed",
            Effect::Slowness => "slowness",
            Effect::Haste => "haste",
            Effect::MiningFatigue => "mining_fatigue",
            Effect::Strength => "strength",
            Effect::InstantHealth => "instant_health",
            Effect::InstantDamage => "instant_damage",
            Effect::JumpBoost => "jump_boost",
            Effect::Nausea => "nausea",
            Effect::Regeneration => "regeneration",
            Effect::Resistance => "resistance",
            Effect::FireResistance => "fire_resistance",
            Effect::WaterBreathing => "water_breathing",
            Effect::Invisibility => "invisibility",
            Effect::Blindness => "blindness",
            Effect::NightVision => "night_vision",
            Effect::Hunger => "hunger",
            Effect::Weakness => "weakness",
            Effect::Poison => "poison",
            Effect::Wither => "wither",
            Effect::HealthBoost => "health_boost",
            Effect::Absorption => "absorption",
            Effect::Saturation => "saturation",
            Effect::Glowing => "glowing",
            Effect::Levitation => "levitation",
            Effect::Luck => "luck",
            Effect::Unluck => "unluck",
            Effect::SlowFalling => "slow_falling",
            Effect::ConduitPower => "conduit_power",
            Effect::DolphinsGrace => "dolphins_grace",
            Effect::BadOmen => "bad_omen",
            Effect::HeroOfTheVillage => "hero_of_the_village",
            Effect::Darkness => "darkness",
            Effect::TrialOmen => "trial_omen",
            Effect::RaidOmen => "raid_omen",
            Effect::WindCharged => "wind_charged",
            Effect::Weaving => "weaving",
            Effect::Oozing => "oozing",
            Effect::Infested => "infested",
            Effect::BreathOfTheNautilus => "breath_of_the_nautilus",
        }
    }

    /// Create an Effect from a protocol ID (varint)
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Effect::Speed),
            1 => Some(Effect::Slowness),
            2 => Some(Effect::Haste),
            3 => Some(Effect::MiningFatigue),
            4 => Some(Effect::Strength),
            5 => Some(Effect::InstantHealth),
            6 => Some(Effect::InstantDamage),
            7 => Some(Effect::JumpBoost),
            8 => Some(Effect::Nausea),
            9 => Some(Effect::Regeneration),
            10 => Some(Effect::Resistance),
            11 => Some(Effect::FireResistance),
            12 => Some(Effect::WaterBreathing),
            13 => Some(Effect::Invisibility),
            14 => Some(Effect::Blindness),
            15 => Some(Effect::NightVision),
            16 => Some(Effect::Hunger),
            17 => Some(Effect::Weakness),
            18 => Some(Effect::Poison),
            19 => Some(Effect::Wither),
            20 => Some(Effect::HealthBoost),
            21 => Some(Effect::Absorption),
            22 => Some(Effect::Saturation),
            23 => Some(Effect::Glowing),
            24 => Some(Effect::Levitation),
            25 => Some(Effect::Luck),
            26 => Some(Effect::Unluck),
            27 => Some(Effect::SlowFalling),
            28 => Some(Effect::ConduitPower),
            29 => Some(Effect::DolphinsGrace),
            30 => Some(Effect::BadOmen),
            31 => Some(Effect::HeroOfTheVillage),
            32 => Some(Effect::Darkness),
            33 => Some(Effect::TrialOmen),
            34 => Some(Effect::RaidOmen),
            35 => Some(Effect::WindCharged),
            36 => Some(Effect::Weaving),
            37 => Some(Effect::Oozing),
            38 => Some(Effect::Infested),
            39 => Some(Effect::BreathOfTheNautilus),
            _ => None,
        }
    }

    /// Get the ordinal (0-based index) of this effect
    pub fn ordinal(self) -> i32 {
        self as i32
    }

    /// Convert Java effect to Bedrock effect ID
    ///
    /// Ported from: org/geysermc/geyser/util/EntityUtils.toBedrockEffectId()
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/EntityUtils.java
    ///
    /// Most effects share the same ID (ordinal + 1), but some differ between platforms.
    pub fn to_bedrock_id(self) -> i32 {
        match self {
            // Java-exclusive effects have no Bedrock equivalent
            Effect::Glowing | Effect::Luck | Effect::Unluck | Effect::DolphinsGrace => 0,
            // Effects with different IDs in Bedrock
            Effect::Levitation => 24,
            Effect::ConduitPower => 26,
            Effect::SlowFalling => 27,
            Effect::BadOmen => 28,
            Effect::HeroOfTheVillage => 29,
            Effect::Darkness => 30,
            Effect::TrialOmen => 31,
            Effect::WindCharged => 32,
            Effect::Weaving => 33,
            Effect::Oozing => 34,
            Effect::Infested => 35,
            Effect::RaidOmen => 36,
            Effect::BreathOfTheNautilus => 37,
            // Default: ordinal + 1 (matches both platforms)
            _ => self.ordinal() + 1,
        }
    }
}
