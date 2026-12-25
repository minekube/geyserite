//! Java update attributes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//!
//! This translator handles attribute updates for living entities (health, speed, etc.).

use crate::entity::{BedrockAttribute, GeyserAttributeType};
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

    /// Parse from Java attribute identifier string
    pub fn from_identifier(id: &str) -> Self {
        match id {
            "minecraft:generic.max_health" | "generic.max_health" => Self::MaxHealth,
            "minecraft:generic.follow_range" | "generic.follow_range" => Self::FollowRange,
            "minecraft:generic.knockback_resistance" | "generic.knockback_resistance" => {
                Self::KnockbackResistance
            }
            "minecraft:generic.movement_speed" | "generic.movement_speed" => Self::MovementSpeed,
            "minecraft:generic.flying_speed" | "generic.flying_speed" => Self::FlyingSpeed,
            "minecraft:generic.attack_damage" | "generic.attack_damage" => Self::AttackDamage,
            "minecraft:generic.attack_knockback" | "generic.attack_knockback" => {
                Self::AttackKnockback
            }
            "minecraft:generic.attack_speed" | "generic.attack_speed" => Self::AttackSpeed,
            "minecraft:generic.armor" | "generic.armor" => Self::Armor,
            "minecraft:generic.armor_toughness" | "generic.armor_toughness" => Self::ArmorToughness,
            "minecraft:generic.luck" | "generic.luck" => Self::Luck,
            "minecraft:generic.jump_strength" | "generic.jump_strength" | "horse.jump_strength" => {
                Self::JumpStrength
            }
            "minecraft:zombie.spawn_reinforcements" | "zombie.spawn_reinforcements" => {
                Self::SpawnReinforcements
            }
            "minecraft:generic.scale" | "generic.scale" => Self::Scale,
            "minecraft:generic.step_height" | "generic.step_height" => Self::StepHeight,
            "minecraft:generic.gravity" | "generic.gravity" => Self::Gravity,
            "minecraft:generic.safe_fall_distance" | "generic.safe_fall_distance" => {
                Self::SafeFallDistance
            }
            "minecraft:generic.fall_damage_multiplier" | "generic.fall_damage_multiplier" => {
                Self::FallDamageMultiplier
            }
            "minecraft:player.block_interaction_range" | "player.block_interaction_range" => {
                Self::BlockInteractionRange
            }
            "minecraft:player.entity_interaction_range" | "player.entity_interaction_range" => {
                Self::EntityInteractionRange
            }
            "minecraft:player.block_break_speed" | "player.block_break_speed" => {
                Self::BlockBreakSpeed
            }
            "minecraft:player.mining_efficiency" | "player.mining_efficiency" => {
                Self::MiningEfficiency
            }
            "minecraft:player.sneaking_speed" | "player.sneaking_speed" => Self::SneakingSpeed,
            "minecraft:player.submerged_mining_speed" | "player.submerged_mining_speed" => {
                Self::SubmergedMiningSpeed
            }
            "minecraft:generic.water_movement_efficiency"
            | "generic.water_movement_efficiency" => Self::WaterMovementEfficiency,
            "minecraft:generic.movement_efficiency" | "generic.movement_efficiency" => {
                Self::MovementEfficiency
            }
            "minecraft:generic.oxygen_bonus" | "generic.oxygen_bonus" => Self::OxygenBonus,
            "minecraft:generic.burning_time" | "generic.burning_time" => Self::BurningTime,
            "minecraft:generic.explosion_knockback_resistance"
            | "generic.explosion_knockback_resistance" => Self::ExplosionKnockbackResistance,
            "minecraft:friction_modifier" => Self::FrictionModifier,
            "minecraft:bounciness" => Self::Bounciness,
            "minecraft:air_drag_modifier" => Self::AirDragModifier,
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
    /// Modifier UUID (for identification)
    pub id: uuid::Uuid,
    /// Amount to modify
    pub amount: f64,
    /// Operation type
    pub operation: ModifierOperation,
}

/// Translator for Java update attributes packets
pub struct JavaUpdateAttributesTranslator;

impl PacketTranslator<ClientboundUpdateAttributesPacket> for JavaUpdateAttributesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAttributesPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!(
                    "UpdateAttributes for unknown entity {}",
                    packet.entity_id
                );
                return;
            }
        };

        // Only living entities have attributes
        if !entity.is_living_entity() {
            tracing::trace!(
                "Ignoring attributes for non-living entity {}",
                packet.entity_id
            );
            return;
        }

        // Convert protocol attributes to internal JavaAttribute format
        let java_attrs: Vec<JavaAttribute> = packet
            .attributes
            .iter()
            .map(|attr| JavaAttribute {
                attribute_type: JavaAttributeType::from_registry_id(attr.attribute_id),
                base: attr.value,
                modifiers: attr
                    .modifiers
                    .iter()
                    .map(|m| AttributeModifier {
                        // Protocol uses string ID now instead of UUID
                        id: uuid::Uuid::nil(), // Modifiers identified by string in protocol
                        amount: m.amount,
                        operation: match m.operation {
                            ProtocolModifierOperation::Add => ModifierOperation::Add,
                            ProtocolModifierOperation::MultiplyBase => ModifierOperation::MultiplyBase,
                            ProtocolModifierOperation::MultiplyTotal => ModifierOperation::MultiplyTotal,
                        },
                    })
                    .collect(),
            })
            .collect();

        // Convert Java attributes to Bedrock attributes
        let mut bedrock_attributes: Vec<BedrockAttribute> = Vec::new();

        for java_attr in &java_attrs {
            // `VehicleComponent` consumes movement attributes independently of
            // Bedrock's presentation attribute packet. Java concrete vehicle
            // classes update these fields in their attribute handlers.
            let vehicle_attribute = match java_attr.attribute_type {
                JavaAttributeType::MovementSpeed => Some(crate::entity::vehicle::VehicleAttribute::MovementSpeed),
                JavaAttributeType::FlyingSpeed => Some(crate::entity::vehicle::VehicleAttribute::FlyingSpeed),
                JavaAttributeType::JumpStrength => Some(crate::entity::vehicle::VehicleAttribute::JumpStrength),
                JavaAttributeType::StepHeight => Some(crate::entity::vehicle::VehicleAttribute::StepHeight),
                JavaAttributeType::Gravity => Some(crate::entity::vehicle::VehicleAttribute::Gravity),
                JavaAttributeType::Scale => Some(crate::entity::vehicle::VehicleAttribute::Scale),
                JavaAttributeType::WaterMovementEfficiency => Some(crate::entity::vehicle::VehicleAttribute::WaterMovementEfficiency),
                JavaAttributeType::MovementEfficiency => Some(crate::entity::vehicle::VehicleAttribute::MovementEfficiency),
                _ => None,
            };
            if let Some(vehicle_attribute) = vehicle_attribute {
                session.set_vehicle_attribute(entity.geyser_id(), vehicle_attribute, java_attr.calculate_value());
            }
            // Check if this attribute maps to a Bedrock attribute
            if let Some(geyser_type) = java_attr
                .attribute_type
                .to_geyser_type_for_protocol(session.protocol_version())
            {
                let value = java_attr.calculate_value() as f32;

                match java_attr.attribute_type {
                    JavaAttributeType::MaxHealth => {
                        // Max health needs special handling
                        // Since 1.18.0, setting max health to 0 or below causes entity death on Bedrock
                        let max_health = value.max(1.0);

                        // Update entity's max_health
                        entity.set_max_health(max_health);

                        // Get current health from entity (clamped to new max if needed)
                        let current_health = entity.health().min(max_health);

                        bedrock_attributes.push(BedrockAttribute::new(
                            geyser_type
                                .bedrock_identifier()
                                .expect("MAX_HEALTH maps to Bedrock HEALTH"),
                            0.0,
                            max_health,
                            current_health.ceil(), // Round up so Bedrock doesn't think entity is dead
                            max_health,
                        ));
                    }
                    JavaAttributeType::Scale => {
                        // Scale is entity data on Bedrock, not an attribute
                        // Send SetEntityDataPacket with SCALE value
                        use bedrock_protocol_rs::packet::{SetEntityDataPacket, EntityProperties};
                        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

                        let mut metadata = EntityDataMap::default();
                        metadata.entries.insert(
                            bedrock_protocol_rs::types::entity_data_id::SCALE,
                            EntityDataValue::Float(value),
                        );

                        let scale_packet = SetEntityDataPacket {
                            runtime_entity_id: entity.geyser_id(),
                            metadata,
                            tick: session.world_cache().game_ticks() as u64,
                            properties: EntityProperties::default(),
                        };
                        session.send_packet(&scale_packet);
                        tracing::trace!("Set entity {} scale to {}", entity.geyser_id(), value);
                    }
                    _ => {
                        // Standard attribute conversion
                        if let Some(attribute) = BedrockAttribute::from_type(geyser_type, value) {
                            bedrock_attributes.push(attribute);
                        }
                    }
                }
            }
        }

        // Send attribute update if we have any
        if !bedrock_attributes.is_empty() {
            send_update_attributes(session, entity.geyser_id(), &bedrock_attributes);
        }
    }
}

/// Send UpdateAttributesPacket to Bedrock client
fn send_update_attributes(
    session: &GeyserSession,
    runtime_id: u64,
    attributes: &[BedrockAttribute],
) {
    use bedrock_protocol_rs::packet::{AttributeData, UpdateAttributesPacket};

    // Convert to Bedrock attribute data format
    let bedrock_attrs: Vec<AttributeData> = attributes
        .iter()
        .map(|attr| AttributeData {
            name: attr.name.to_string(),
            minimum: attr.min,
            maximum: attr.max,
            value: attr.value,
            default_minimum: attr.min,
            default_maximum: attr.max,
            default_value: attr.default,
            modifiers: Vec::new(),
        })
        .collect();

    let packet = UpdateAttributesPacket {
        runtime_entity_id: runtime_id,
        attributes: bedrock_attrs,
        tick: 0,
    };

    session.send_packet(&packet);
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
    fn test_attribute_type_parsing() {
        assert_eq!(
            JavaAttributeType::from_identifier("minecraft:generic.max_health"),
            JavaAttributeType::MaxHealth
        );
        assert_eq!(
            JavaAttributeType::from_identifier("generic.movement_speed"),
            JavaAttributeType::MovementSpeed
        );
        assert_eq!(
            JavaAttributeType::from_identifier("unknown_attr"),
            JavaAttributeType::Unknown
        );
    }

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
                id: uuid::Uuid::nil(),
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
                id: uuid::Uuid::nil(),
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
