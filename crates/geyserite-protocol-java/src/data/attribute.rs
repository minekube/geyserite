//! Entity attribute types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java

/// Entity attribute types (builtin)
///
/// Represents standard Minecraft entity attributes with their identifiers
/// and default/min/max values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum AttributeType {
    Armor = 0,
    ArmorToughness = 1,
    AttackDamage = 2,
    AttackKnockback = 3,
    AttackSpeed = 4,
    BlockBreakSpeed = 5,
    BlockInteractionRange = 6,
    BurningTime = 7,
    CameraDistance = 8,
    ExplosionKnockbackResistance = 9,
    EntityInteractionRange = 10,
    FallDamageMultiplier = 11,
    FlyingSpeed = 12,
    FollowRange = 13,
    Gravity = 14,
    JumpStrength = 15,
    KnockbackResistance = 16,
    Luck = 17,
    MaxAbsorption = 18,
    MaxHealth = 19,
    MiningEfficiency = 20,
    MovementEfficiency = 21,
    MovementSpeed = 22,
    OxygenBonus = 23,
    SafeFallDistance = 24,
    Scale = 25,
    SneakingSpeed = 26,
    SpawnReinforcements = 27,
    StepHeight = 28,
    SubmergedMiningSpeed = 29,
    SweepingDamageRatio = 30,
    TemptRange = 31,
    WaterMovementEfficiency = 32,
    WaypointTransmitRange = 33,
    WaypointReceiveRange = 34,
}

impl AttributeType {
    /// Get attribute from ordinal ID
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0 => Some(Self::Armor),
            1 => Some(Self::ArmorToughness),
            2 => Some(Self::AttackDamage),
            3 => Some(Self::AttackKnockback),
            4 => Some(Self::AttackSpeed),
            5 => Some(Self::BlockBreakSpeed),
            6 => Some(Self::BlockInteractionRange),
            7 => Some(Self::BurningTime),
            8 => Some(Self::CameraDistance),
            9 => Some(Self::ExplosionKnockbackResistance),
            10 => Some(Self::EntityInteractionRange),
            11 => Some(Self::FallDamageMultiplier),
            12 => Some(Self::FlyingSpeed),
            13 => Some(Self::FollowRange),
            14 => Some(Self::Gravity),
            15 => Some(Self::JumpStrength),
            16 => Some(Self::KnockbackResistance),
            17 => Some(Self::Luck),
            18 => Some(Self::MaxAbsorption),
            19 => Some(Self::MaxHealth),
            20 => Some(Self::MiningEfficiency),
            21 => Some(Self::MovementEfficiency),
            22 => Some(Self::MovementSpeed),
            23 => Some(Self::OxygenBonus),
            24 => Some(Self::SafeFallDistance),
            25 => Some(Self::Scale),
            26 => Some(Self::SneakingSpeed),
            27 => Some(Self::SpawnReinforcements),
            28 => Some(Self::StepHeight),
            29 => Some(Self::SubmergedMiningSpeed),
            30 => Some(Self::SweepingDamageRatio),
            31 => Some(Self::TemptRange),
            32 => Some(Self::WaterMovementEfficiency),
            33 => Some(Self::WaypointTransmitRange),
            34 => Some(Self::WaypointReceiveRange),
            _ => None,
        }
    }

    /// Get the ordinal ID
    pub fn id(&self) -> u32 {
        *self as u32
    }

    /// Get the identifier string (e.g., "minecraft:armor")
    pub fn identifier(&self) -> &'static str {
        match self {
            Self::Armor => "minecraft:armor",
            Self::ArmorToughness => "minecraft:armor_toughness",
            Self::AttackDamage => "minecraft:attack_damage",
            Self::AttackKnockback => "minecraft:attack_knockback",
            Self::AttackSpeed => "minecraft:attack_speed",
            Self::BlockBreakSpeed => "minecraft:block_break_speed",
            Self::BlockInteractionRange => "minecraft:block_interaction_range",
            Self::BurningTime => "minecraft:burning_time",
            Self::CameraDistance => "minecraft:camera_distance",
            Self::ExplosionKnockbackResistance => "minecraft:explosion_knockback_resistance",
            Self::EntityInteractionRange => "minecraft:entity_interaction_range",
            Self::FallDamageMultiplier => "minecraft:fall_damage_multiplier",
            Self::FlyingSpeed => "minecraft:flying_speed",
            Self::FollowRange => "minecraft:follow_range",
            Self::Gravity => "minecraft:gravity",
            Self::JumpStrength => "minecraft:jump_strength",
            Self::KnockbackResistance => "minecraft:knockback_resistance",
            Self::Luck => "minecraft:luck",
            Self::MaxAbsorption => "minecraft:max_absorption",
            Self::MaxHealth => "minecraft:max_health",
            Self::MiningEfficiency => "minecraft:mining_efficiency",
            Self::MovementEfficiency => "minecraft:movement_efficiency",
            Self::MovementSpeed => "minecraft:movement_speed",
            Self::OxygenBonus => "minecraft:oxygen_bonus",
            Self::SafeFallDistance => "minecraft:safe_fall_distance",
            Self::Scale => "minecraft:scale",
            Self::SneakingSpeed => "minecraft:sneaking_speed",
            Self::SpawnReinforcements => "minecraft:spawn_reinforcements",
            Self::StepHeight => "minecraft:step_height",
            Self::SubmergedMiningSpeed => "minecraft:submerged_mining_speed",
            Self::SweepingDamageRatio => "minecraft:sweeping_damage_ratio",
            Self::TemptRange => "minecraft:tempt_range",
            Self::WaterMovementEfficiency => "minecraft:water_movement_efficiency",
            Self::WaypointTransmitRange => "minecraft:waypoint_transmit_range",
            Self::WaypointReceiveRange => "minecraft:waypoint_receive_range",
        }
    }

    /// Get default value for this attribute
    pub fn default_value(&self) -> f64 {
        match self {
            Self::Armor => 0.0,
            Self::ArmorToughness => 0.0,
            Self::AttackDamage => 2.0,
            Self::AttackKnockback => 0.0,
            Self::AttackSpeed => 4.0,
            Self::BlockBreakSpeed => 1.0,
            Self::BlockInteractionRange => 4.5,
            Self::BurningTime => 1.0,
            Self::CameraDistance => 4.0,
            Self::ExplosionKnockbackResistance => 0.0,
            Self::EntityInteractionRange => 3.0,
            Self::FallDamageMultiplier => 1.0,
            Self::FlyingSpeed => 0.4,
            Self::FollowRange => 32.0,
            Self::Gravity => 0.08,
            Self::JumpStrength => 0.42,
            Self::KnockbackResistance => 0.0,
            Self::Luck => 0.0,
            Self::MaxAbsorption => 0.0,
            Self::MaxHealth => 20.0,
            Self::MiningEfficiency => 0.0,
            Self::MovementEfficiency => 0.0,
            Self::MovementSpeed => 0.7,
            Self::OxygenBonus => 0.0,
            Self::SafeFallDistance => 3.0,
            Self::Scale => 1.0,
            Self::SneakingSpeed => 0.3,
            Self::SpawnReinforcements => 0.0,
            Self::StepHeight => 0.6,
            Self::SubmergedMiningSpeed => 0.2,
            Self::SweepingDamageRatio => 0.0,
            Self::TemptRange => 10.0,
            Self::WaterMovementEfficiency => 0.0,
            Self::WaypointTransmitRange => 0.0,
            Self::WaypointReceiveRange => 0.0,
        }
    }

    /// Get minimum value for this attribute
    pub fn min_value(&self) -> f64 {
        match self {
            Self::Gravity | Self::Luck | Self::SafeFallDistance => -1024.0,
            _ => 0.0,
        }
    }

    /// Get maximum value for this attribute
    pub fn max_value(&self) -> f64 {
        match self {
            Self::Armor => 30.0,
            Self::ArmorToughness => 20.0,
            Self::AttackDamage | Self::FollowRange | Self::MaxAbsorption | Self::TemptRange => 2048.0,
            Self::AttackKnockback => 5.0,
            Self::AttackSpeed | Self::BlockBreakSpeed | Self::BurningTime | Self::Luck |
            Self::MaxHealth | Self::MiningEfficiency | Self::MovementSpeed | Self::OxygenBonus |
            Self::SafeFallDistance => 1024.0,
            Self::BlockInteractionRange | Self::EntityInteractionRange => 64.0,
            Self::CameraDistance => 32.0,
            Self::ExplosionKnockbackResistance | Self::KnockbackResistance |
            Self::MovementEfficiency | Self::SneakingSpeed | Self::SpawnReinforcements |
            Self::SweepingDamageRatio | Self::WaterMovementEfficiency => 1.0,
            Self::FallDamageMultiplier => 100.0,
            Self::FlyingSpeed => 1024.0,
            Self::Gravity => 1.0,
            Self::JumpStrength => 32.0,
            Self::Scale => 16.0,
            Self::StepHeight => 10.0,
            Self::SubmergedMiningSpeed => 20.0,
            Self::WaypointTransmitRange | Self::WaypointReceiveRange => 6.0e7,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attribute_from_id() {
        assert_eq!(AttributeType::from_id(0), Some(AttributeType::Armor));
        assert_eq!(AttributeType::from_id(19), Some(AttributeType::MaxHealth));
        assert_eq!(AttributeType::from_id(100), None);
    }

    #[test]
    fn test_attribute_identifier() {
        assert_eq!(AttributeType::MaxHealth.identifier(), "minecraft:max_health");
        assert_eq!(AttributeType::MovementSpeed.identifier(), "minecraft:movement_speed");
    }

    #[test]
    fn test_attribute_default_value() {
        assert_eq!(AttributeType::MaxHealth.default_value(), 20.0);
        assert_eq!(AttributeType::Gravity.default_value(), 0.08);
    }
}
