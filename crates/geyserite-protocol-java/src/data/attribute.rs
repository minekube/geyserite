//! Entity attribute types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java

use std::ops::RangeInclusive;

/// The attributes Java has, in the order of their ids
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum AttributeType {
    AirDragModifier,
    Armor,
    ArmorToughness,
    AttackDamage,
    AttackKnockback,
    AttackSpeed,
    BelowNameDistance,
    BlockBreakSpeed,
    BlockInteractionRange,
    Bounciness,
    BurningTime,
    CameraDistance,
    ExplosionKnockbackResistance,
    EntityInteractionRange,
    FallDamageMultiplier,
    FlyingSpeed,
    FollowRange,
    FrictionModifier,
    Gravity,
    JumpStrength,
    KnockbackResistance,
    Luck,
    MaxAbsorption,
    MaxHealth,
    MiningEfficiency,
    MovementEfficiency,
    MovementSpeed,
    NameTagDistance,
    OxygenBonus,
    SafeFallDistance,
    Scale,
    SneakingSpeed,
    SpawnReinforcements,
    StepHeight,
    SubmergedMiningSpeed,
    SweepingDamageRatio,
    TemptRange,
    WaterMovementEfficiency,
    WaypointTransmitRange,
    WaypointReceiveRange,
}

struct Definition {
    attribute: AttributeType,
    identifier: &'static str,
    default: f64,
    range: RangeInclusive<f64>,
}

const fn define(
    attribute: AttributeType,
    identifier: &'static str,
    default: f64,
    range: RangeInclusive<f64>,
) -> Definition {
    Definition { attribute, identifier, default, range }
}

const DEFINITIONS: [Definition; 40] = [
    define(AttributeType::AirDragModifier, "minecraft:air_drag_modifier", 1.0, 0.0..=2048.0),
    define(AttributeType::Armor, "minecraft:armor", 0.0, 0.0..=30.0),
    define(AttributeType::ArmorToughness, "minecraft:armor_toughness", 0.0, 0.0..=20.0),
    define(AttributeType::AttackDamage, "minecraft:attack_damage", 2.0, 0.0..=2048.0),
    define(AttributeType::AttackKnockback, "minecraft:attack_knockback", 0.0, 0.0..=5.0),
    define(AttributeType::AttackSpeed, "minecraft:attack_speed", 4.0, 0.0..=1024.0),
    define(AttributeType::BelowNameDistance, "minecraft:below_name_distance", 10.0, 0.0..=512.0),
    define(AttributeType::BlockBreakSpeed, "minecraft:block_break_speed", 1.0, 0.0..=1024.0),
    define(AttributeType::BlockInteractionRange, "minecraft:block_interaction_range", 4.5, 0.0..=64.0),
    define(AttributeType::Bounciness, "minecraft:bounciness", 0.0, 0.0..=1.0),
    define(AttributeType::BurningTime, "minecraft:burning_time", 1.0, 0.0..=1024.0),
    define(AttributeType::CameraDistance, "minecraft:camera_distance", 4.0, 0.0..=32.0),
    define(AttributeType::ExplosionKnockbackResistance, "minecraft:explosion_knockback_resistance", 0.0, 0.0..=1.0),
    define(AttributeType::EntityInteractionRange, "minecraft:entity_interaction_range", 3.0, 0.0..=64.0),
    define(AttributeType::FallDamageMultiplier, "minecraft:fall_damage_multiplier", 1.0, 0.0..=100.0),
    define(AttributeType::FlyingSpeed, "minecraft:flying_speed", 0.4, 0.0..=1024.0),
    define(AttributeType::FollowRange, "minecraft:follow_range", 32.0, 0.0..=2048.0),
    define(AttributeType::FrictionModifier, "minecraft:friction_modifier", 1.0, 0.0..=2048.0),
    define(AttributeType::Gravity, "minecraft:gravity", 0.08, -1.0..=1.0),
    define(AttributeType::JumpStrength, "minecraft:jump_strength", 0.42, 0.0..=32.0),
    define(AttributeType::KnockbackResistance, "minecraft:knockback_resistance", 0.0, -2.0..=1.0),
    define(AttributeType::Luck, "minecraft:luck", 0.0, -1024.0..=1024.0),
    define(AttributeType::MaxAbsorption, "minecraft:max_absorption", 0.0, 0.0..=2048.0),
    define(AttributeType::MaxHealth, "minecraft:max_health", 20.0, 1.0..=1024.0),
    define(AttributeType::MiningEfficiency, "minecraft:mining_efficiency", 0.0, 0.0..=1024.0),
    define(AttributeType::MovementEfficiency, "minecraft:movement_efficiency", 0.0, 0.0..=1.0),
    define(AttributeType::MovementSpeed, "minecraft:movement_speed", 0.7, 0.0..=1024.0),
    define(AttributeType::NameTagDistance, "minecraft:name_tag_distance", 64.0, 0.0..=512.0),
    define(AttributeType::OxygenBonus, "minecraft:oxygen_bonus", 0.0, 0.0..=1024.0),
    define(AttributeType::SafeFallDistance, "minecraft:safe_fall_distance", 3.0, -1024.0..=1024.0),
    define(AttributeType::Scale, "minecraft:scale", 1.0, 0.0625..=16.0),
    define(AttributeType::SneakingSpeed, "minecraft:sneaking_speed", 0.3, 0.0..=1.0),
    define(AttributeType::SpawnReinforcements, "minecraft:spawn_reinforcements", 0.0, 0.0..=1.0),
    define(AttributeType::StepHeight, "minecraft:step_height", 0.6, 0.0..=10.0),
    define(AttributeType::SubmergedMiningSpeed, "minecraft:submerged_mining_speed", 0.2, 0.0..=20.0),
    define(AttributeType::SweepingDamageRatio, "minecraft:sweeping_damage_ratio", 0.0, 0.0..=1.0),
    define(AttributeType::TemptRange, "minecraft:tempt_range", 10.0, 0.0..=2048.0),
    define(AttributeType::WaterMovementEfficiency, "minecraft:water_movement_efficiency", 0.0, 0.0..=1.0),
    define(AttributeType::WaypointTransmitRange, "minecraft:waypoint_transmit_range", 0.0, 0.0..=60000000.0),
    define(AttributeType::WaypointReceiveRange, "minecraft:waypoint_receive_range", 0.0, 0.0..=60000000.0),
];

impl AttributeType {
    pub fn from_id(id: u32) -> Option<Self> {
        DEFINITIONS.get(id as usize).map(|it| it.attribute)
    }

    pub fn id(&self) -> u32 {
        *self as u32
    }

    fn definition(&self) -> &'static Definition {
        &DEFINITIONS[*self as usize]
    }

    pub fn identifier(&self) -> &'static str {
        self.definition().identifier
    }

    pub fn default_value(&self) -> f64 {
        self.definition().default
    }

    pub fn min_value(&self) -> f64 {
        *self.definition().range.start()
    }

    pub fn max_value(&self) -> f64 {
        *self.definition().range.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_the_ones_of_java_26_2() {
        for (id, definition) in DEFINITIONS.iter().enumerate() {
            assert_eq!(definition.attribute.id(), id as u32);
        }
        assert_eq!(AttributeType::from_id(0), Some(AttributeType::AirDragModifier));
        assert_eq!(AttributeType::from_id(23), Some(AttributeType::MaxHealth));
        assert_eq!(AttributeType::from_id(100), None);
    }

    #[test]
    fn values_come_from_the_attribute() {
        assert_eq!(AttributeType::MaxHealth.identifier(), "minecraft:max_health");
        assert_eq!(AttributeType::Gravity.default_value(), 0.08);
        assert_eq!(AttributeType::Gravity.min_value(), -1.0);
        assert_eq!(AttributeType::Scale.max_value(), 16.0);
    }
}
