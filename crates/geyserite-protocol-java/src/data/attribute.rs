//! Entity attribute types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/attribute/AttributeType.java

macro_rules! attribute_types {
    ($($variant:ident = ($identifier:literal, $default:literal, $min:literal, $max:literal),)*) => {
        /// Entity attribute types (builtin), in the order of their IDs
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum AttributeType {
            $($variant,)*
        }

        impl AttributeType {
            const VALUES: &'static [Self] = &[$(Self::$variant,)*];

            /// Get the identifier string (e.g., "minecraft:armor")
            pub fn identifier(&self) -> &'static str {
                match self {
                    $(Self::$variant => $identifier,)*
                }
            }

            /// Get default value for this attribute
            pub fn default_value(&self) -> f64 {
                match self {
                    $(Self::$variant => $default,)*
                }
            }

            /// Get minimum value for this attribute
            pub fn min_value(&self) -> f64 {
                match self {
                    $(Self::$variant => $min,)*
                }
            }

            /// Get maximum value for this attribute
            pub fn max_value(&self) -> f64 {
                match self {
                    $(Self::$variant => $max,)*
                }
            }
        }
    };
}

// Identifier, default, minimum and maximum
attribute_types! {
    AirDragModifier = ("minecraft:air_drag_modifier", 1.0, 0.0, 2048.0),
    Armor = ("minecraft:armor", 0.0, 0.0, 30.0),
    ArmorToughness = ("minecraft:armor_toughness", 0.0, 0.0, 20.0),
    AttackDamage = ("minecraft:attack_damage", 2.0, 0.0, 2048.0),
    AttackKnockback = ("minecraft:attack_knockback", 0.0, 0.0, 5.0),
    AttackSpeed = ("minecraft:attack_speed", 4.0, 0.0, 1024.0),
    BelowNameDistance = ("minecraft:below_name_distance", 10.0, 0.0, 512.0),
    BlockBreakSpeed = ("minecraft:block_break_speed", 1.0, 0.0, 1024.0),
    BlockInteractionRange = ("minecraft:block_interaction_range", 4.5, 0.0, 64.0),
    Bounciness = ("minecraft:bounciness", 0.0, 0.0, 1.0),
    BurningTime = ("minecraft:burning_time", 1.0, 0.0, 1024.0),
    CameraDistance = ("minecraft:camera_distance", 4.0, 0.0, 32.0),
    ExplosionKnockbackResistance = ("minecraft:explosion_knockback_resistance", 0.0, 0.0, 1.0),
    EntityInteractionRange = ("minecraft:entity_interaction_range", 3.0, 0.0, 64.0),
    FallDamageMultiplier = ("minecraft:fall_damage_multiplier", 1.0, 0.0, 100.0),
    FlyingSpeed = ("minecraft:flying_speed", 0.4, 0.0, 1024.0),
    FollowRange = ("minecraft:follow_range", 32.0, 0.0, 2048.0),
    FrictionModifier = ("minecraft:friction_modifier", 1.0, 0.0, 2048.0),
    Gravity = ("minecraft:gravity", 0.08, -1.0, 1.0),
    JumpStrength = ("minecraft:jump_strength", 0.42, 0.0, 32.0),
    KnockbackResistance = ("minecraft:knockback_resistance", 0.0, -2.0, 1.0),
    Luck = ("minecraft:luck", 0.0, -1024.0, 1024.0),
    MaxAbsorption = ("minecraft:max_absorption", 0.0, 0.0, 2048.0),
    MaxHealth = ("minecraft:max_health", 20.0, 1.0, 1024.0),
    MiningEfficiency = ("minecraft:mining_efficiency", 0.0, 0.0, 1024.0),
    MovementEfficiency = ("minecraft:movement_efficiency", 0.0, 0.0, 1.0),
    MovementSpeed = ("minecraft:movement_speed", 0.7, 0.0, 1024.0),
    NameTagDistance = ("minecraft:name_tag_distance", 64.0, 0.0, 512.0),
    OxygenBonus = ("minecraft:oxygen_bonus", 0.0, 0.0, 1024.0),
    SafeFallDistance = ("minecraft:safe_fall_distance", 3.0, -1024.0, 1024.0),
    Scale = ("minecraft:scale", 1.0, 0.0625, 16.0),
    SneakingSpeed = ("minecraft:sneaking_speed", 0.3, 0.0, 1.0),
    SpawnReinforcements = ("minecraft:spawn_reinforcements", 0.0, 0.0, 1.0),
    StepHeight = ("minecraft:step_height", 0.6, 0.0, 10.0),
    SubmergedMiningSpeed = ("minecraft:submerged_mining_speed", 0.2, 0.0, 20.0),
    SweepingDamageRatio = ("minecraft:sweeping_damage_ratio", 0.0, 0.0, 1.0),
    TemptRange = ("minecraft:tempt_range", 10.0, 0.0, 2048.0),
    WaterMovementEfficiency = ("minecraft:water_movement_efficiency", 0.0, 0.0, 1.0),
    WaypointTransmitRange = ("minecraft:waypoint_transmit_range", 0.0, 0.0, 6.0e7),
    WaypointReceiveRange = ("minecraft:waypoint_receive_range", 0.0, 0.0, 6.0e7),
}

impl AttributeType {
    /// Get attribute from ordinal ID
    pub fn from_id(id: u32) -> Option<Self> {
        Self::VALUES.get(id as usize).copied()
    }

    /// Get the ordinal ID
    pub fn id(&self) -> u32 {
        *self as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attribute_from_id() {
        assert_eq!(AttributeType::from_id(1), Some(AttributeType::Armor));
        assert_eq!(AttributeType::from_id(23), Some(AttributeType::MaxHealth));
        assert_eq!(AttributeType::from_id(39), Some(AttributeType::WaypointReceiveRange));
        assert_eq!(AttributeType::from_id(40), None);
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
