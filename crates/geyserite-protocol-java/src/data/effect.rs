//! Mob effect types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/Effect.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/Effect.java

crate::packet::numbered! {
    /// Mob effect types in Java Edition
    ///
    /// The ordinal value corresponds to the protocol ID minus one
    /// (e.g., SPEED has ordinal 0 but protocol ID 1).
    enum Effect: i32 {
        Speed, Slowness, Haste, MiningFatigue, Strength, InstantHealth, InstantDamage, JumpBoost,
        Nausea, Regeneration, Resistance, FireResistance, WaterBreathing, Invisibility, Blindness,
        NightVision, Hunger, Weakness, Poison, Wither, HealthBoost, Absorption, Saturation, Glowing,
        Levitation, Luck, Unluck, SlowFalling, ConduitPower, DolphinsGrace, BadOmen,
        HeroOfTheVillage, Darkness, TrialOmen, RaidOmen, WindCharged, Weaving, Oozing, Infested,
        BreathOfTheNautilus, Freezing,
    }
}

impl Effect {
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
            Effect::Freezing => "freezing",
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
