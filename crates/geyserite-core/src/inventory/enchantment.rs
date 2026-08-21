//! Bedrock enchantment mappings
//!
//! Ported from: org/geysermc/geyser/inventory/item/BedrockEnchantment.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/BedrockEnchantment.java
//!
//! This enum represents all enchantments that exist in Bedrock Edition.
//! The ordinal value (index) is the Bedrock enchantment ID.

use std::collections::HashMap;
use std::sync::LazyLock;

/// Bedrock enchantment types
///
/// The enum variant index corresponds to the Bedrock enchantment ID.
/// Some Java enchantments don't exist in Bedrock and map to None.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BedrockEnchantment {
    Protection = 0,
    FireProtection = 1,
    FeatherFalling = 2,
    BlastProtection = 3,
    ProjectileProtection = 4,
    Thorns = 5,
    Respiration = 6,
    DepthStrider = 7,
    AquaAffinity = 8,
    Sharpness = 9,
    Smite = 10,
    BaneOfArthropods = 11,
    Knockback = 12,
    FireAspect = 13,
    Looting = 14,
    Efficiency = 15,
    SilkTouch = 16,
    Unbreaking = 17,
    Fortune = 18,
    Power = 19,
    Punch = 20,
    Flame = 21,
    Infinity = 22,
    LuckOfTheSea = 23,
    Lure = 24,
    FrostWalker = 25,
    Mending = 26,
    BindingCurse = 27,
    VanishingCurse = 28,
    Impaling = 29,
    Riptide = 30,
    Loyalty = 31,
    Channeling = 32,
    Multishot = 33,
    Piercing = 34,
    QuickCharge = 35,
    SoulSpeed = 36,
    SwiftSneak = 37,
    WindBurst = 38,
    Density = 39,
    Breach = 40,
    Lunge = 41,
}

impl BedrockEnchantment {
    /// Bedrock's sentinel used to render an enchantment which exists only on Java Edition.
    ///
    /// Matches Java's `BedrockEnchantment.INVALID = values().length + 1` rather than a
    /// hard-coded protocol number, so adding a real Bedrock enchantment preserves the gap.
    pub const INVALID: u8 = ALL_ENCHANTMENTS.len() as u8 + 1;
    /// Get the Bedrock enchantment ID (same as enum ordinal)
    pub fn id(self) -> u8 {
        self as u8
    }

    /// Get the Java identifier for this enchantment
    pub fn java_identifier(&self) -> &'static str {
        match self {
            Self::Protection => "minecraft:protection",
            Self::FireProtection => "minecraft:fire_protection",
            Self::FeatherFalling => "minecraft:feather_falling",
            Self::BlastProtection => "minecraft:blast_protection",
            Self::ProjectileProtection => "minecraft:projectile_protection",
            Self::Thorns => "minecraft:thorns",
            Self::Respiration => "minecraft:respiration",
            Self::DepthStrider => "minecraft:depth_strider",
            Self::AquaAffinity => "minecraft:aqua_affinity",
            Self::Sharpness => "minecraft:sharpness",
            Self::Smite => "minecraft:smite",
            Self::BaneOfArthropods => "minecraft:bane_of_arthropods",
            Self::Knockback => "minecraft:knockback",
            Self::FireAspect => "minecraft:fire_aspect",
            Self::Looting => "minecraft:looting",
            Self::Efficiency => "minecraft:efficiency",
            Self::SilkTouch => "minecraft:silk_touch",
            Self::Unbreaking => "minecraft:unbreaking",
            Self::Fortune => "minecraft:fortune",
            Self::Power => "minecraft:power",
            Self::Punch => "minecraft:punch",
            Self::Flame => "minecraft:flame",
            Self::Infinity => "minecraft:infinity",
            Self::LuckOfTheSea => "minecraft:luck_of_the_sea",
            Self::Lure => "minecraft:lure",
            Self::FrostWalker => "minecraft:frost_walker",
            Self::Mending => "minecraft:mending",
            Self::BindingCurse => "minecraft:binding_curse",
            Self::VanishingCurse => "minecraft:vanishing_curse",
            Self::Impaling => "minecraft:impaling",
            Self::Riptide => "minecraft:riptide",
            Self::Loyalty => "minecraft:loyalty",
            Self::Channeling => "minecraft:channeling",
            Self::Multishot => "minecraft:multishot",
            Self::Piercing => "minecraft:piercing",
            Self::QuickCharge => "minecraft:quick_charge",
            Self::SoulSpeed => "minecraft:soul_speed",
            Self::SwiftSneak => "minecraft:swift_sneak",
            Self::WindBurst => "minecraft:wind_burst",
            Self::Density => "minecraft:density",
            Self::Breach => "minecraft:breach",
            Self::Lunge => "minecraft:lunge",
        }
    }

    /// Get a Bedrock enchantment from its ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Protection),
            1 => Some(Self::FireProtection),
            2 => Some(Self::FeatherFalling),
            3 => Some(Self::BlastProtection),
            4 => Some(Self::ProjectileProtection),
            5 => Some(Self::Thorns),
            6 => Some(Self::Respiration),
            7 => Some(Self::DepthStrider),
            8 => Some(Self::AquaAffinity),
            9 => Some(Self::Sharpness),
            10 => Some(Self::Smite),
            11 => Some(Self::BaneOfArthropods),
            12 => Some(Self::Knockback),
            13 => Some(Self::FireAspect),
            14 => Some(Self::Looting),
            15 => Some(Self::Efficiency),
            16 => Some(Self::SilkTouch),
            17 => Some(Self::Unbreaking),
            18 => Some(Self::Fortune),
            19 => Some(Self::Power),
            20 => Some(Self::Punch),
            21 => Some(Self::Flame),
            22 => Some(Self::Infinity),
            23 => Some(Self::LuckOfTheSea),
            24 => Some(Self::Lure),
            25 => Some(Self::FrostWalker),
            26 => Some(Self::Mending),
            27 => Some(Self::BindingCurse),
            28 => Some(Self::VanishingCurse),
            29 => Some(Self::Impaling),
            30 => Some(Self::Riptide),
            31 => Some(Self::Loyalty),
            32 => Some(Self::Channeling),
            33 => Some(Self::Multishot),
            34 => Some(Self::Piercing),
            35 => Some(Self::QuickCharge),
            36 => Some(Self::SoulSpeed),
            37 => Some(Self::SwiftSneak),
            38 => Some(Self::WindBurst),
            39 => Some(Self::Density),
            40 => Some(Self::Breach),
            41 => Some(Self::Lunge),
            _ => None,
        }
    }

    /// Get a Bedrock enchantment from its Java identifier
    pub fn from_java_identifier(id: &str) -> Option<Self> {
        JAVA_TO_BEDROCK.get(id).copied()
    }
}

/// Lazy-initialized map from Java identifier to Bedrock enchantment
static JAVA_TO_BEDROCK: LazyLock<HashMap<&'static str, BedrockEnchantment>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for enchant in ALL_ENCHANTMENTS {
        map.insert(enchant.java_identifier(), *enchant);
    }
    map
});

/// All Bedrock enchantments in order
const ALL_ENCHANTMENTS: &[BedrockEnchantment] = &[
    BedrockEnchantment::Protection,
    BedrockEnchantment::FireProtection,
    BedrockEnchantment::FeatherFalling,
    BedrockEnchantment::BlastProtection,
    BedrockEnchantment::ProjectileProtection,
    BedrockEnchantment::Thorns,
    BedrockEnchantment::Respiration,
    BedrockEnchantment::DepthStrider,
    BedrockEnchantment::AquaAffinity,
    BedrockEnchantment::Sharpness,
    BedrockEnchantment::Smite,
    BedrockEnchantment::BaneOfArthropods,
    BedrockEnchantment::Knockback,
    BedrockEnchantment::FireAspect,
    BedrockEnchantment::Looting,
    BedrockEnchantment::Efficiency,
    BedrockEnchantment::SilkTouch,
    BedrockEnchantment::Unbreaking,
    BedrockEnchantment::Fortune,
    BedrockEnchantment::Power,
    BedrockEnchantment::Punch,
    BedrockEnchantment::Flame,
    BedrockEnchantment::Infinity,
    BedrockEnchantment::LuckOfTheSea,
    BedrockEnchantment::Lure,
    BedrockEnchantment::FrostWalker,
    BedrockEnchantment::Mending,
    BedrockEnchantment::BindingCurse,
    BedrockEnchantment::VanishingCurse,
    BedrockEnchantment::Impaling,
    BedrockEnchantment::Riptide,
    BedrockEnchantment::Loyalty,
    BedrockEnchantment::Channeling,
    BedrockEnchantment::Multishot,
    BedrockEnchantment::Piercing,
    BedrockEnchantment::QuickCharge,
    BedrockEnchantment::SoulSpeed,
    BedrockEnchantment::SwiftSneak,
    BedrockEnchantment::WindBurst,
    BedrockEnchantment::Density,
    BedrockEnchantment::Breach,
    BedrockEnchantment::Lunge,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enchantment_ids() {
        assert_eq!(BedrockEnchantment::Protection.id(), 0);
        assert_eq!(BedrockEnchantment::Sharpness.id(), 9);
        assert_eq!(BedrockEnchantment::Mending.id(), 26);
        assert_eq!(BedrockEnchantment::Lunge.id(), 41);
        assert_eq!(BedrockEnchantment::INVALID, 43);
    }

    #[test]
    fn test_from_id() {
        assert_eq!(
            BedrockEnchantment::from_id(0),
            Some(BedrockEnchantment::Protection)
        );
        assert_eq!(
            BedrockEnchantment::from_id(9),
            Some(BedrockEnchantment::Sharpness)
        );
        assert_eq!(BedrockEnchantment::from_id(42), None);
    }

    #[test]
    fn test_from_java_identifier() {
        assert_eq!(
            BedrockEnchantment::from_java_identifier("minecraft:sharpness"),
            Some(BedrockEnchantment::Sharpness)
        );
        assert_eq!(
            BedrockEnchantment::from_java_identifier("minecraft:mending"),
            Some(BedrockEnchantment::Mending)
        );
        assert_eq!(
            BedrockEnchantment::from_java_identifier("minecraft:unknown"),
            None
        );
    }
}
