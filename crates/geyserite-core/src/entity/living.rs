//! The attributes and equipment slots of living entities
//!
//! Ported from: org/geysermc/geyser/entity/attribute/GeyserAttributeType.java


/// Equipment slots for living entities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlot {
    MainHand,
    OffHand,
    Boots,
    Leggings,
    Chestplate,
    Helmet,
    Body,
    Saddle,
}

impl EquipmentSlot {
    /// Convert from Java ordinal
    pub fn from_java_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::MainHand),
            1 => Some(Self::OffHand),
            2 => Some(Self::Boots),
            3 => Some(Self::Leggings),
            4 => Some(Self::Chestplate),
            5 => Some(Self::Helmet),
            6 => Some(Self::Body),
            7 => Some(Self::Saddle),
            _ => None,
        }
    }
}

/// Geyser attribute types
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GeyserAttributeType {
    FollowRange,
    KnockbackResistance,
    MovementSpeed,
    FlyingSpeed,
    AttackDamage,
    HorseJumpStrength,
    Luck,
    FrictionModifier,
    Bounciness,
    AirDragModifier,
    Armor,
    ArmorToughness,
    AttackKnockback,
    AttackSpeed,
    MaxHealth,
    Scale,
    BlockInteractionRange,
    MiningEfficiency,
    BlockBreakSpeed,
    SubmergedMiningSpeed,
    Absorption,
    Exhaustion,
    Experience,
    ExperienceLevel,
    Health,
    Hunger,
    Saturation,
}

impl GeyserAttributeType {
    /// Returns the Java registry identifier, where the attribute exists on Java Edition.
    pub fn java_identifier(&self) -> Option<&'static str> {
        match self {
            Self::Absorption | Self::Exhaustion | Self::Experience | Self::ExperienceLevel
            | Self::Health | Self::Hunger | Self::Saturation => None,
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed => Some("minecraft:movement_speed"),
            Self::FlyingSpeed => Some("minecraft:flying_speed"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            Self::FrictionModifier => Some("minecraft:friction_modifier"),
            Self::Bounciness => Some("minecraft:bounciness"),
            Self::AirDragModifier => Some("minecraft:air_drag_modifier"),
            Self::Armor => Some("minecraft:armor"),
            Self::ArmorToughness => Some("minecraft:armor_toughness"),
            Self::AttackKnockback => Some("minecraft:attack_knockback"),
            Self::AttackSpeed => Some("minecraft:attack_speed"),
            Self::MaxHealth => Some("minecraft:max_health"),
            Self::Scale => Some("minecraft:scale"),
            Self::BlockInteractionRange => Some("minecraft:block_interaction_range"),
            Self::MiningEfficiency => Some("minecraft:mining_efficiency"),
            Self::BlockBreakSpeed => Some("minecraft:block_break_speed"),
            Self::SubmergedMiningSpeed => Some("minecraft:submerged_mining_speed"),
        }
    }

    /// Returns the Bedrock identifier, where the attribute can be sent to Bedrock.
    pub fn bedrock_identifier(&self) -> Option<&'static str> {
        match self {
            Self::Armor
            | Self::ArmorToughness
            | Self::AttackKnockback
            | Self::AttackSpeed
            | Self::MaxHealth
            | Self::Scale
            | Self::BlockInteractionRange
            | Self::MiningEfficiency
            | Self::BlockBreakSpeed
            | Self::SubmergedMiningSpeed => None,
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed | Self::FlyingSpeed => Some("minecraft:movement"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:horse.jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            Self::FrictionModifier => Some("minecraft:friction_modifier"),
            Self::Bounciness => Some("minecraft:bounciness"),
            Self::AirDragModifier => Some("minecraft:air_drag_modifier"),
            Self::Absorption => Some("minecraft:absorption"),
            Self::Exhaustion => Some("minecraft:player.exhaustion"),
            Self::Experience => Some("minecraft:player.experience"),
            Self::ExperienceLevel => Some("minecraft:player.level"),
            Self::Health => Some("minecraft:health"),
            Self::Hunger => Some("minecraft:player.hunger"),
            Self::Saturation => Some("minecraft:player.saturation"),
        }
    }

    /// Get minimum value
    pub fn minimum(&self) -> f32 {
        match self {
            Self::FollowRange => 0.0,
            Self::KnockbackResistance => 0.0,
            Self::MovementSpeed => 0.0,
            Self::FlyingSpeed => 0.0,
            Self::AttackDamage => 0.0,
            Self::HorseJumpStrength => 0.0,
            Self::Luck => -1024.0,
            Self::FrictionModifier => 0.0,
            Self::Bounciness => 0.0,
            Self::AirDragModifier => 0.0,
            Self::Armor => 0.0,
            Self::ArmorToughness => 0.0,
            Self::AttackKnockback => 1.5,
            Self::AttackSpeed => 0.0,
            Self::MaxHealth => 0.0,
            Self::Scale => 0.0625,
            Self::BlockInteractionRange => 0.0,
            Self::MiningEfficiency => 0.0,
            Self::BlockBreakSpeed => 0.0,
            Self::SubmergedMiningSpeed => 0.0,
            Self::Absorption => 0.0,
            Self::Exhaustion => 0.0,
            Self::Experience => 0.0,
            Self::ExperienceLevel => 0.0,
            Self::Health => 0.0,
            Self::Hunger => 0.0,
            Self::Saturation => 0.0,
        }
    }

    /// Get maximum value
    pub fn maximum(&self) -> f32 {
        match self {
            Self::FollowRange => 2048.0,
            Self::KnockbackResistance => 1.0,
            Self::MovementSpeed => 1024.0,
            Self::FlyingSpeed => 1024.0,
            Self::AttackDamage => 2048.0,
            Self::HorseJumpStrength => 2.0,
            Self::Luck => 1024.0,
            Self::FrictionModifier => 2048.0,
            Self::Bounciness => 2048.0,
            Self::AirDragModifier => 1.0,
            Self::Armor => 30.0,
            Self::ArmorToughness => 20.0,
            Self::AttackKnockback => f32::MAX,
            Self::AttackSpeed => 1024.0,
            Self::MaxHealth => 1024.0,
            Self::Scale => 16.0,
            Self::BlockInteractionRange => 64.0,
            Self::MiningEfficiency => 1024.0,
            Self::BlockBreakSpeed => 1024.0,
            Self::SubmergedMiningSpeed => 20.0,
            Self::Absorption => 1024.0,
            Self::Exhaustion => 20.0,
            Self::Experience => 1.0,
            Self::ExperienceLevel => 24791.0,
            Self::Health => 1024.0,
            Self::Hunger => 20.0,
            Self::Saturation => 20.0,
        }
    }

    /// Returns the Java-defined default value.
    pub fn default_value(&self) -> f32 {
        match self {
            Self::FollowRange => 32.0,
            Self::KnockbackResistance | Self::Luck | Self::AirDragModifier | Self::Armor
            | Self::ArmorToughness | Self::AttackKnockback | Self::MiningEfficiency
            | Self::Absorption | Self::Exhaustion | Self::Experience | Self::ExperienceLevel => 0.0,
            Self::MovementSpeed => 0.1,
            Self::FlyingSpeed => 0.4000000059604645,
            Self::AttackDamage => 1.0,
            Self::HorseJumpStrength => 0.7,
            Self::FrictionModifier | Self::Bounciness | Self::BlockBreakSpeed | Self::Scale => 1.0,
            Self::AttackSpeed => 4.0,
            Self::MaxHealth | Self::Health | Self::Hunger | Self::Saturation => 20.0,
            Self::BlockInteractionRange => 4.5,
            Self::SubmergedMiningSpeed => 0.2,
        }
    }
}

/// Bedrock attribute data
#[derive(Debug, Clone, Copy)]
pub struct BedrockAttribute {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub default: f32,
}

impl BedrockAttribute {
    pub fn new(name: &'static str, min: f32, max: f32, value: f32, default: f32) -> Self {
        Self {
            name,
            min,
            max,
            value,
            default,
        }
    }

    /// Creates the Bedrock representation when the attribute has a Bedrock equivalent.
    ///
    /// Matches `GeyserAttributeType.getAttribute(value, maximum)`: the caller controls the
    /// current and maximum values while Java's minimum/default domain remains canonical.
    pub fn from_type(attr_type: GeyserAttributeType, value: f32) -> Option<Self> {
        Self::from_type_with_maximum(attr_type, value, attr_type.maximum())
    }

    pub fn from_type_with_maximum(
        attr_type: GeyserAttributeType,
        value: f32,
        maximum: f32,
    ) -> Option<Self> {
        Some(Self {
            name: attr_type.bedrock_identifier()?,
            min: attr_type.minimum(),
            max: maximum,
            value,
            default: attr_type.default_value(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equipment_slot_from_ordinal() {
        assert_eq!(
            EquipmentSlot::from_java_ordinal(0),
            Some(EquipmentSlot::MainHand)
        );
        assert_eq!(
            EquipmentSlot::from_java_ordinal(5),
            Some(EquipmentSlot::Helmet)
        );
        assert_eq!(EquipmentSlot::from_java_ordinal(10), None);
    }

    #[test]
    fn geyser_attribute_type_preserves_java_and_bedrock_domains() {
        assert_eq!(
            GeyserAttributeType::MovementSpeed.java_identifier(),
            Some("minecraft:movement_speed")
        );
        assert_eq!(
            GeyserAttributeType::MovementSpeed.bedrock_identifier(),
            Some("minecraft:movement")
        );
        assert_eq!(GeyserAttributeType::Luck.minimum(), -1024.0);
        assert_eq!(GeyserAttributeType::BlockInteractionRange.default_value(), 4.5);

        let health = BedrockAttribute::from_type_with_maximum(
            GeyserAttributeType::Health,
            13.0,
            40.0,
        )
        .expect("health has a Bedrock representation");
        assert_eq!(health.name, "minecraft:health");
        assert_eq!(health.min, 0.0);
        assert_eq!(health.max, 40.0);
        assert_eq!(health.value, 13.0);
        assert_eq!(health.default, 20.0);

        assert!(BedrockAttribute::from_type(GeyserAttributeType::Armor, 6.0).is_none());
        assert_eq!(GeyserAttributeType::Absorption.java_identifier(), None);
    }
}
