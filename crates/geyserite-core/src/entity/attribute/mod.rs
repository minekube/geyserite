//! Entity attribute types
//!
//! Ported from: org/geysermc/geyser/entity/attribute/GeyserAttributeType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/attribute/GeyserAttributeType.java
//!
//! Defines attribute types that map between Java Edition and Bedrock Edition.
//! Some attributes exist only on Java, some only on Bedrock, and some are shared.

/// Geyser attribute type - maps between Java and Bedrock attribute systems
///
/// Each attribute has:
/// - Java identifier (None if Bedrock-only)
/// - Bedrock identifier (None if Java-only)
/// - Minimum, maximum, and default values
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GeyserAttributeType {
    // Universal Attributes (exist on both platforms)
    FollowRange,
    KnockbackResistance,
    MovementSpeed,
    FlyingSpeed,
    AttackDamage,
    HorseJumpStrength,
    Luck,

    // Java-only Attributes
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

    // Bedrock-only Attributes
    Absorption,
    Exhaustion,
    Experience,
    ExperienceLevel,
    Health,
    Hunger,
    Saturation,
}

impl GeyserAttributeType {
    /// Get the Java Edition identifier, if this attribute exists on Java
    pub fn java_identifier(&self) -> Option<&'static str> {
        match self {
            // Universal
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed => Some("minecraft:movement_speed"),
            Self::FlyingSpeed => Some("minecraft:flying_speed"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            // Java-only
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
            // Bedrock-only
            Self::Absorption => None,
            Self::Exhaustion => None,
            Self::Experience => None,
            Self::ExperienceLevel => None,
            Self::Health => None,
            Self::Hunger => None,
            Self::Saturation => None,
        }
    }

    /// Get the Bedrock Edition identifier, if this attribute exists on Bedrock
    pub fn bedrock_identifier(&self) -> Option<&'static str> {
        match self {
            // Universal
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed => Some("minecraft:movement"),
            Self::FlyingSpeed => Some("minecraft:movement"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:horse.jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            // Java-only (no Bedrock equivalent)
            Self::Armor => None,
            Self::ArmorToughness => None,
            Self::AttackKnockback => None,
            Self::AttackSpeed => None,
            Self::MaxHealth => None,
            Self::Scale => None,
            Self::BlockInteractionRange => None,
            Self::MiningEfficiency => None,
            Self::BlockBreakSpeed => None,
            Self::SubmergedMiningSpeed => None,
            // Bedrock-only
            Self::Absorption => Some("minecraft:absorption"),
            Self::Exhaustion => Some("minecraft:player.exhaustion"),
            Self::Experience => Some("minecraft:player.experience"),
            Self::ExperienceLevel => Some("minecraft:player.level"),
            Self::Health => Some("minecraft:health"),
            Self::Hunger => Some("minecraft:player.hunger"),
            Self::Saturation => Some("minecraft:player.saturation"),
        }
    }

    /// Get the minimum value for this attribute
    pub fn minimum(&self) -> f32 {
        match self {
            Self::FollowRange => 0.0,
            Self::KnockbackResistance => 0.0,
            Self::MovementSpeed => 0.0,
            Self::FlyingSpeed => 0.0,
            Self::AttackDamage => 0.0,
            Self::HorseJumpStrength => 0.0,
            Self::Luck => -1024.0,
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

    /// Get the maximum value for this attribute
    pub fn maximum(&self) -> f32 {
        match self {
            Self::FollowRange => 2048.0,
            Self::KnockbackResistance => 1.0,
            Self::MovementSpeed => 1024.0,
            Self::FlyingSpeed => 1024.0,
            Self::AttackDamage => 2048.0,
            Self::HorseJumpStrength => 2.0,
            Self::Luck => 1024.0,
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

    /// Get the default value for this attribute
    pub fn default_value(&self) -> f32 {
        match self {
            Self::FollowRange => 32.0,
            Self::KnockbackResistance => 0.0,
            Self::MovementSpeed => 0.1,
            Self::FlyingSpeed => 0.4000000059604645,
            Self::AttackDamage => 1.0,
            Self::HorseJumpStrength => 0.7,
            Self::Luck => 0.0,
            Self::Armor => 0.0,
            Self::ArmorToughness => 0.0,
            Self::AttackKnockback => 0.0,
            Self::AttackSpeed => 4.0,
            Self::MaxHealth => 20.0,
            Self::Scale => 1.0,
            Self::BlockInteractionRange => 4.5,
            Self::MiningEfficiency => 0.0,
            Self::BlockBreakSpeed => 1.0,
            Self::SubmergedMiningSpeed => 0.2,
            Self::Absorption => 0.0,
            Self::Exhaustion => 0.0,
            Self::Experience => 0.0,
            Self::ExperienceLevel => 0.0,
            Self::Health => 20.0,
            Self::Hunger => 20.0,
            Self::Saturation => 20.0,
        }
    }

    /// Create Bedrock attribute data with default value
    /// Returns None if this attribute doesn't exist on Bedrock
    pub fn get_attribute(&self) -> Option<AttributeData> {
        self.get_attribute_with_value(self.default_value())
    }

    /// Create Bedrock attribute data with specified value
    /// Returns None if this attribute doesn't exist on Bedrock
    pub fn get_attribute_with_value(&self, value: f32) -> Option<AttributeData> {
        self.get_attribute_full(value, self.maximum())
    }

    /// Create Bedrock attribute data with specified value and maximum
    /// Returns None if this attribute doesn't exist on Bedrock
    pub fn get_attribute_full(&self, value: f32, maximum: f32) -> Option<AttributeData> {
        let bedrock_id = self.bedrock_identifier()?;
        Some(AttributeData {
            name: bedrock_id.to_string(),
            minimum: self.minimum(),
            maximum,
            value,
            default: self.default_value(),
        })
    }
}

/// Bedrock attribute data structure
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeData {
    /// Attribute identifier
    pub name: String,
    /// Minimum value
    pub minimum: f32,
    /// Maximum value
    pub maximum: f32,
    /// Current value
    pub value: f32,
    /// Default value
    pub default: f32,
}

impl AttributeData {
    /// Create new attribute data
    pub fn new(name: impl Into<String>, minimum: f32, maximum: f32, value: f32, default: f32) -> Self {
        Self {
            name: name.into(),
            minimum,
            maximum,
            value,
            default,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_universal_attributes_have_both_ids() {
        assert!(GeyserAttributeType::MovementSpeed.java_identifier().is_some());
        assert!(GeyserAttributeType::MovementSpeed.bedrock_identifier().is_some());
    }

    #[test]
    fn test_java_only_attributes() {
        assert!(GeyserAttributeType::Armor.java_identifier().is_some());
        assert!(GeyserAttributeType::Armor.bedrock_identifier().is_none());
    }

    #[test]
    fn test_bedrock_only_attributes() {
        assert!(GeyserAttributeType::Health.java_identifier().is_none());
        assert!(GeyserAttributeType::Health.bedrock_identifier().is_some());
    }

    #[test]
    fn test_get_attribute() {
        let attr = GeyserAttributeType::Health.get_attribute();
        assert!(attr.is_some());
        let data = attr.unwrap();
        assert_eq!(data.name, "minecraft:health");
        assert_eq!(data.value, 20.0);
    }

    #[test]
    fn test_java_only_returns_none() {
        let attr = GeyserAttributeType::Armor.get_attribute();
        assert!(attr.is_none());
    }
}
