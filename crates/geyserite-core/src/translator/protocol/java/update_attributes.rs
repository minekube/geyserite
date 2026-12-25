//! Java update attributes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//!
//! This translator handles attribute updates for living entities (health, speed, etc.).

use crate::entity::GeyserAttributeType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock 26.30 introduced the friction, bounciness, and air-drag attributes.
///
/// Matches `GameProtocol.is26_30orHigher(session.protocolVersion())` in Geyser.
const FRICTION_ATTRIBUTES_PROTOCOL: i32 = 1001;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::{
    AttributeModifierJava, ClientboundUpdateAttributesPacket, EntityAttribute,
    ModifierOperation as ProtocolModifierOperation,
};

/// Java attribute with modifiers (for internal processing)
#[derive(Debug, Clone)]
pub struct JavaAttribute {
    /// The attribute type
    pub attribute_type: JavaAttributeType,
    /// Base value
    pub base: f64,
    /// Modifiers applied to the base value
    pub modifiers: Vec<AttributeModifier>,
}

impl JavaAttribute {
    /// Calculate the final value with all modifiers applied
    pub fn calculate_value(&self) -> f64 {
        let mut value = self.base;

        // Apply additive modifiers first (operation 0)
        for modifier in &self.modifiers {
            if modifier.operation == ModifierOperation::Add {
                value += modifier.amount;
            }
        }

        // Apply multiplicative base modifiers (operation 1)
        let mut multiply_base = 1.0;
        for modifier in &self.modifiers {
            if modifier.operation == ModifierOperation::MultiplyBase {
                multiply_base += modifier.amount;
            }
        }
        value *= multiply_base;

        // Apply multiplicative total modifiers (operation 2)
        for modifier in &self.modifiers {
            if modifier.operation == ModifierOperation::MultiplyTotal {
                value *= 1.0 + modifier.amount;
            }
        }

        value
    }
}

/// Java attribute types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JavaAttributeType {
    AirDragModifier,
    MaxHealth,
    FollowRange,
    KnockbackResistance,
    MovementSpeed,
    FlyingSpeed,
    AttackDamage,
    AttackKnockback,
    AttackSpeed,
    Armor,
    ArmorToughness,
    Luck,
    JumpStrength,
    SpawnReinforcements,
    Scale,
    StepHeight,
    Gravity,
    SafeFallDistance,
    FallDamageMultiplier,
    BlockInteractionRange,
    Bounciness,
    EntityInteractionRange,
    BlockBreakSpeed,
    MiningEfficiency,
    SneakingSpeed,
    SubmergedMiningSpeed,
    SwimmingSpeed,
    WaterMovementEfficiency,
    MovementEfficiency,
    OxygenBonus,
    BurningTime,
    CameraDistance,
    ExplosionKnockbackResistance,
    FrictionModifier,
    /// Unknown/unhandled attribute
    Unknown,
}

impl JavaAttributeType {
    /// Parse from registry ID (ordinal from MCProtocolLib AttributeType.Builtin)
    /// IDs are based on the enum ordinal in:
    /// org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java
    pub fn from_registry_id(id: i32) -> Self {
        match id {
            // AttributeType.Builtin in the MCProtocolLib 26.2 revision used by
            // Geyser@fac896ef3. The wire value is the enum ordinal.
            0 => Self::AirDragModifier,
            1 => Self::Armor,
            2 => Self::ArmorToughness,
            3 => Self::AttackDamage,
            4 => Self::AttackKnockback,
            5 => Self::AttackSpeed,
            7 => Self::BlockBreakSpeed,
            8 => Self::BlockInteractionRange,
            9 => Self::Bounciness,
            10 => Self::BurningTime,
            11 => Self::CameraDistance,
            12 => Self::ExplosionKnockbackResistance,
            13 => Self::EntityInteractionRange,
            14 => Self::FallDamageMultiplier,
            15 => Self::FlyingSpeed,
            16 => Self::FollowRange,
            17 => Self::FrictionModifier,
            18 => Self::Gravity,
            19 => Self::JumpStrength,
            20 => Self::KnockbackResistance,
            21 => Self::Luck,
            23 => Self::MaxHealth,
            24 => Self::MiningEfficiency,
            25 => Self::MovementEfficiency,
            26 => Self::MovementSpeed,
            28 => Self::OxygenBonus,
            29 => Self::SafeFallDistance,
            30 => Self::Scale,
            31 => Self::SneakingSpeed,
            32 => Self::SpawnReinforcements,
            33 => Self::StepHeight,
            34 => Self::SubmergedMiningSpeed,
            37 => Self::WaterMovementEfficiency,
            _ => Self::Unknown,
        }
    }

    /// Convert to Geyser attribute type (if mappable to Bedrock)
    pub fn to_geyser_type(&self) -> Option<GeyserAttributeType> {
        match self {
            Self::MaxHealth => Some(GeyserAttributeType::Health),
            Self::MovementSpeed => Some(GeyserAttributeType::MovementSpeed),
            Self::AttackDamage => Some(GeyserAttributeType::AttackDamage),
            Self::FollowRange => Some(GeyserAttributeType::FollowRange),
            Self::KnockbackResistance => Some(GeyserAttributeType::KnockbackResistance),
            Self::JumpStrength => Some(GeyserAttributeType::HorseJumpStrength),
            Self::FlyingSpeed => Some(GeyserAttributeType::FlyingSpeed),
            Self::Scale => Some(GeyserAttributeType::Scale),
            Self::FrictionModifier => Some(GeyserAttributeType::FrictionModifier),
            Self::Bounciness => Some(GeyserAttributeType::Bounciness),
            Self::AirDragModifier => Some(GeyserAttributeType::AirDragModifier),
            _ => None, // Many Java attributes don't have Bedrock equivalents
        }
    }

    /// Converts this Java attribute when the negotiated Bedrock protocol supports it.
    ///
    /// `minecraft:friction_modifier`, `minecraft:bounciness`, and
    /// `minecraft:air_drag_modifier` are absent before Bedrock protocol 1001 (26.30),
    /// so sending them to older clients would produce unsupported attribute updates.
    pub fn to_geyser_type_for_protocol(
        &self,
        protocol_version: i32,
    ) -> Option<GeyserAttributeType> {
        if matches!(
            self,
            Self::FrictionModifier | Self::Bounciness | Self::AirDragModifier
        ) && protocol_version < FRICTION_ATTRIBUTES_PROTOCOL
        {
            return None;
        }

        self.to_geyser_type()
    }
}

/// Attribute modifier operation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierOperation {
    /// Add to the base value
    Add = 0,
    /// Multiply the base value
    MultiplyBase = 1,
    /// Multiply the total value
    MultiplyTotal = 2,
}

/// Attribute modifier
#[derive(Debug, Clone)]
pub struct AttributeModifier {
    /// Amount to modify
    pub amount: f64,
    /// Operation type
    pub operation: ModifierOperation,
}

/// Translator for Java update attributes packets
pub struct JavaUpdateAttributesTranslator;

impl PacketTranslator<ClientboundUpdateAttributesPacket> for JavaUpdateAttributesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAttributesPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        if !entity.is_living_entity() {
            return;
        }
        let cx = entity.cx(session);
        let mut bedrock = Vec::new();
        for attribute in packet.attributes {
            cx.class().update_attribute(cx, &attribute.into(), &mut bedrock);
        }
        cx.send_attributes(&bedrock);
    }
}

impl From<EntityAttribute> for JavaAttribute {
    fn from(attribute: EntityAttribute) -> Self {
        let modifiers = attribute.modifiers.into_iter()
            .map(|modifier| AttributeModifier {
                amount: modifier.amount,
                operation: match modifier.operation {
                    ProtocolModifierOperation::Add => ModifierOperation::Add,
                    ProtocolModifierOperation::MultiplyBase => ModifierOperation::MultiplyBase,
                    ProtocolModifierOperation::MultiplyTotal => ModifierOperation::MultiplyTotal,
                },
            })
            .collect();
        Self {
            attribute_type: JavaAttributeType::from_registry_id(attribute.attribute_id),
            base: attribute.value,
            modifiers,
        }
    }
}

impl JavaUpdateAttributesTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaUpdateAttributesTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attribute_calculation() {
        // Base value only
        let attr = JavaAttribute {
            attribute_type: JavaAttributeType::MaxHealth,
            base: 20.0,
            modifiers: vec![],
        };
        assert!((attr.calculate_value() - 20.0).abs() < 0.001);

        // With additive modifier
        let attr = JavaAttribute {
            attribute_type: JavaAttributeType::MaxHealth,
            base: 20.0,
            modifiers: vec![AttributeModifier {
                amount: 4.0,
                operation: ModifierOperation::Add,
            }],
        };
        assert!((attr.calculate_value() - 24.0).abs() < 0.001);

        // With multiplicative base modifier
        let attr = JavaAttribute {
            attribute_type: JavaAttributeType::MovementSpeed,
            base: 0.1,
            modifiers: vec![AttributeModifier {
                amount: 0.5, // +50%
                operation: ModifierOperation::MultiplyBase,
            }],
        };
        assert!((attr.calculate_value() - 0.15).abs() < 0.001);
    }

    #[test]
    fn test_geyser_type_conversion() {
        assert_eq!(
            JavaAttributeType::MaxHealth.to_geyser_type(),
            Some(GeyserAttributeType::Health)
        );
        assert_eq!(
            JavaAttributeType::MovementSpeed.to_geyser_type(),
            Some(GeyserAttributeType::MovementSpeed)
        );
        assert_eq!(JavaAttributeType::Armor.to_geyser_type(), None);
    }

    #[test]
    fn test_new_attributes_are_gated_at_v1001() {
        for attribute in [
            JavaAttributeType::FrictionModifier,
            JavaAttributeType::Bounciness,
            JavaAttributeType::AirDragModifier,
        ] {
            assert_eq!(attribute.to_geyser_type_for_protocol(975), None);
            assert!(attribute.to_geyser_type_for_protocol(1001).is_some());
        }

        // Existing attributes are valid for the complete supported range.
        assert_eq!(
            JavaAttributeType::MovementSpeed.to_geyser_type_for_protocol(924),
            Some(GeyserAttributeType::MovementSpeed)
        );
    }

    #[test]
    fn test_from_registry_id() {
        // Test known attribute IDs (ordinals from MCProtocolLib AttributeType.Builtin)
        assert_eq!(JavaAttributeType::from_registry_id(0), JavaAttributeType::AirDragModifier);
        assert_eq!(JavaAttributeType::from_registry_id(3), JavaAttributeType::AttackDamage);
        assert_eq!(JavaAttributeType::from_registry_id(9), JavaAttributeType::Bounciness);
        assert_eq!(JavaAttributeType::from_registry_id(17), JavaAttributeType::FrictionModifier);
        assert_eq!(JavaAttributeType::from_registry_id(23), JavaAttributeType::MaxHealth);
        assert_eq!(JavaAttributeType::from_registry_id(26), JavaAttributeType::MovementSpeed);
        assert_eq!(JavaAttributeType::from_registry_id(30), JavaAttributeType::Scale);
        // Unknown ID
        assert_eq!(JavaAttributeType::from_registry_id(999), JavaAttributeType::Unknown);
    }

    #[test]
    fn test_protocol_packet_creation() {
        // Test creating protocol packet
        let packet = ClientboundUpdateAttributesPacket {
            entity_id: 42,
            attributes: vec![EntityAttribute {
                attribute_id: 19, // MaxHealth
                value: 20.0,
                modifiers: vec![],
            }],
        };
        assert_eq!(packet.entity_id, 42);
        assert_eq!(packet.attributes.len(), 1);
        assert_eq!(packet.attributes[0].attribute_id, 19);
    }
}
