//! Java update attributes translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateAttributesTranslator.java
//!
//! This translator handles attribute updates for living entities (health, speed, etc.).

use crate::entity::{BedrockAttribute, Entity, GeyserAttributeType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java attribute with modifiers
#[derive(Debug, Clone)]
pub struct JavaAttribute {
    /// The attribute type (e.g., "minecraft:generic.max_health")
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
    /// Unknown/unhandled attribute
    Unknown,
}

impl JavaAttributeType {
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
            _ => None, // Many Java attributes don't have Bedrock equivalents
        }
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

/// Java update attributes packet
#[derive(Debug, Clone)]
pub struct ClientboundUpdateAttributesPacket {
    /// The entity ID
    pub entity_id: i32,
    /// Attributes to update
    pub attributes: Vec<JavaAttribute>,
}

/// Translator for Java update attributes packets
pub struct JavaUpdateAttributesTranslator;

impl PacketTranslator<ClientboundUpdateAttributesPacket> for JavaUpdateAttributesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAttributesPacket) {
        // Get the entity
        let entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.entity_id)
        };

        let entity = match entity {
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

        // Convert Java attributes to Bedrock attributes
        let mut bedrock_attributes: Vec<BedrockAttribute> = Vec::new();

        for java_attr in &packet.attributes {
            // Check if this attribute maps to a Bedrock attribute
            if let Some(geyser_type) = java_attr.attribute_type.to_geyser_type() {
                let value = java_attr.calculate_value() as f32;

                match java_attr.attribute_type {
                    JavaAttributeType::MaxHealth => {
                        // Max health needs special handling
                        // Since 1.18.0, setting max health to 0 or below causes entity death on Bedrock
                        let max_health = value.max(1.0);
                        // TODO: Update entity's max_health and create proper health attribute
                        bedrock_attributes.push(BedrockAttribute::new(
                            geyser_type.bedrock_identifier(),
                            0.0,
                            max_health,
                            max_health, // Current health (should be from entity state)
                            max_health,
                        ));
                    }
                    JavaAttributeType::Scale => {
                        // Scale is entity data on Bedrock, not an attribute
                        // Send SetEntityDataPacket with SCALE value
                        use bedrock_protocol_rs::packet::{SetEntityDataPacket, EntityProperties};
                        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

                        let mut metadata = EntityDataMap::default();
                        // SCALE key is 56 in Bedrock entity data
                        metadata.entries.insert(56, EntityDataValue::Float(value));

                        let scale_packet = SetEntityDataPacket {
                            runtime_entity_id: entity.geyser_id(),
                            metadata,
                            tick: session.world_cache().world_ticks() as u64,
                            properties: EntityProperties::default(),
                        };
                        session.send_packet(&scale_packet);
                        tracing::trace!("Set entity {} scale to {}", entity.geyser_id(), value);
                    }
                    _ => {
                        // Standard attribute conversion
                        bedrock_attributes.push(BedrockAttribute::from_type(geyser_type, value));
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
}
