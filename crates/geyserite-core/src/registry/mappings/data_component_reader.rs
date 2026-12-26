//! The Java components that a mappings file gives to a custom item
//!
//! Ported from: org/geysermc/geyser/registry/mappings/components/DataComponentReaders.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/DataComponentReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/AttackRangeReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/BooleanComponentReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/ConsumableReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/EnchantableReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/EquippableReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/FoodPropertiesReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/IntComponentReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/KineticWeaponReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/PrimitiveComponentReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/RepairableReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/SwingAnimationReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/ToolReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/UnitReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/UseCooldownReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/components/readers/UseEffectsReader.java

use geyserite_api::item::custom::v2::component::{java, Unit};
use geyserite_api::{add_component, CustomItemDefinitionBuilder, Holders, Identifier};
use serde_json::Value;

use super::util::node_reader::{
    boolean, bounded_float, bounded_int, float, identifier, is_primitive, non_negative_double,
    non_negative_int, one_of, positive_double, positive_int, tag, MappingResult, Node, ReadResult,
};
use crate::item::custom_v2::GeyserCustomItemDefinitionBuilder;

const ANIMATIONS: &[(&str, java::ConsumeAnimation)] = &[
    ("none", java::ConsumeAnimation::None),
    ("eat", java::ConsumeAnimation::Eat),
    ("drink", java::ConsumeAnimation::Drink),
    ("block", java::ConsumeAnimation::Block),
    ("bow", java::ConsumeAnimation::Bow),
    ("spear", java::ConsumeAnimation::Spear),
    ("crossbow", java::ConsumeAnimation::Crossbow),
    ("spyglass", java::ConsumeAnimation::Spyglass),
    ("brush", java::ConsumeAnimation::Brush),
];

const EQUIPMENT_SLOTS: &[(&str, java::EquipmentSlot)] = &[
    ("head", java::EquipmentSlot::Head),
    ("chest", java::EquipmentSlot::Chest),
    ("legs", java::EquipmentSlot::Legs),
    ("feet", java::EquipmentSlot::Feet),
    ("body", java::EquipmentSlot::Body),
    ("saddle", java::EquipmentSlot::Saddle),
];

/// Adds a component to a custom item, or removes it if the key starts with an exclamation mark
pub fn read_data_component(
    builder: &mut GeyserCustomItemDefinitionBuilder,
    key: &str,
    value: &Value,
    definition: &Node,
) -> MappingResult<()> {
    const TASK: &str = "reading data components";
    if let Some(removed) = key.strip_prefix('!') {
        let removed = Identifier::parse(removed)
            .map_err(|error| definition.error(TASK, &format!("{error} ({key})")))?;
        return builder.remove_component(removed).map_err(|error| definition.error(TASK, &error));
    }
    let node = definition.inside(value, format!("component {key}"));
    let identifier = Identifier::parse(key).map(|key| key.to_string()).unwrap_or_default();
    let added = match identifier.as_str() {
        "minecraft:consumable" => {
            let consumable = java::JavaConsumable {
                consume_seconds: node
                    .optional("consume_seconds", positive_double)?
                    .map_or(1.6, |seconds| seconds as f32),
                animation: node
                    .optional("animation", one_of("Animation", ANIMATIONS))?
                    .unwrap_or(java::ConsumeAnimation::Eat),
            };
            add_component(builder, &java::consumable(), consumable)
        }
        "minecraft:equippable" => {
            let slot = node.required("slot", one_of("EquipmentSlot", EQUIPMENT_SLOTS))?;
            add_component(builder, &java::equippable(), java::JavaEquippable { slot })
        }
        "minecraft:food" => {
            let food = java::JavaFoodProperties {
                nutrition: node.optional("nutrition", non_negative_int)?.unwrap_or(0),
                saturation: node.optional("saturation", non_negative_double)?.unwrap_or(0.0) as f32,
                can_always_eat: node.optional("can_always_eat", boolean)?.unwrap_or(false),
            };
            add_component(builder, &java::food(), food)
        }
        "minecraft:max_damage" => {
            let value = primitive(&node, bounded_int(0, i32::MAX))?;
            add_component(builder, &java::max_damage(), value)
        }
        "minecraft:max_stack_size" => {
            let value = primitive(&node, bounded_int(1, 99))?;
            add_component(builder, &java::max_stack_size(), value)
        }
        "minecraft:use_cooldown" => {
            let cooldown = java::JavaUseCooldown {
                seconds: node.required("seconds", positive_double)? as f32,
                cooldown_group: node.optional("cooldown_group", self::identifier)?,
            };
            add_component(builder, &java::use_cooldown(), cooldown)
        }
        "minecraft:enchantable" => {
            let value = match non_negative_int(value) {
                Ok(value) if is_primitive(node.value) => value,
                _ => node.without_context().required("value", non_negative_int)?,
            };
            add_component(builder, &java::enchantable(), value)
        }
        "minecraft:tool" => {
            let can_destroy = node.optional("can_destroy_blocks_in_creative", boolean)?;
            let tool = java::JavaTool {
                rules: Vec::new(),
                default_mining_speed: 0.0,
                can_destroy_blocks_in_creative: can_destroy.unwrap_or(true),
            };
            add_component(builder, &java::tool(), tool)
        }
        "minecraft:repairable" => {
            let repairable = java::JavaRepairable { items: read_holders(&node)? };
            add_component(builder, &java::repairable(), repairable)
        }
        "minecraft:enchantment_glint_override" => {
            let value = primitive(&node, boolean)?;
            add_component(builder, &java::enchantment_glint_override(), value)
        }
        "minecraft:attack_range" => {
            let reach = |key, default| {
                Ok(node.optional(key, bounded_float(0.0, 64.0))?.unwrap_or(default))
            };
            let range = java::JavaAttackRange {
                min_reach: reach("min_reach", 0.0)?,
                max_reach: reach("max_reach", 3.0)?,
                min_creative_reach: reach("min_creative_reach", 0.0)?,
                max_creative_reach: reach("max_creative_reach", 5.0)?,
                hitbox_margin: node
                    .optional("hitbox_margin", bounded_float(0.0, 1.0))?
                    .unwrap_or(0.3),
            };
            add_component(builder, &java::attack_range(), range)
        }
        "minecraft:kinetic_weapon" => {
            let delay_ticks = node.optional("delay_ticks", non_negative_int)?.unwrap_or(0);
            let conditions = node.object()?.get("dismount_conditions");
            let dismount_conditions =
                conditions.map(|value| read_kinetic_condition(&node.with(value))).transpose()?;
            let weapon = java::JavaKineticWeapon { delay_ticks, dismount_conditions };
            add_component(builder, &java::kinetic_weapon(), weapon)
        }
        "minecraft:piercing_weapon" => {
            add_component(builder, &java::piercing_weapon(), java::JavaPiercingWeapon)
        }
        "minecraft:swing_animation" | "minecraft:attack_animation" => {
            let duration = node.optional("duration", positive_int)?.unwrap_or(6);
            #[expect(deprecated, reason = "it still has to work")]
            let component = match identifier.as_str() {
                "minecraft:swing_animation" => java::swing_animation(),
                _ => java::attack_animation(),
            };
            add_component(builder, &component, java::JavaSwingAnimation { duration })
        }
        "minecraft:cooking_fuel" => add_component(builder, &java::cooking_fuel(), Unit),
        "minecraft:compostable" => add_component(builder, &java::compostable(), Unit),
        "minecraft:use_effects" => {
            let speed = node.optional("speed_multiplier", bounded_float(0.0, 1.0))?;
            let effects = java::JavaUseEffects { speed_multiplier: speed.unwrap_or(0.2) };
            add_component(builder, &java::use_effects(), effects)
        }
        _ => return Err(definition.error(TASK, &format!("unknown data component {key}"))),
    };
    added.map_err(|error| node.error(TASK, &error))
}

fn primitive<T>(node: &Node, reader: impl Fn(&Value) -> ReadResult<T>) -> MappingResult<T> {
    const TASK: &str = "reading component";
    if !is_primitive(node.value) {
        return Err(node.error(TASK, "value must be a primitive"));
    }
    node.read(TASK, reader)
}

fn read_kinetic_condition(node: &Node) -> MappingResult<java::JavaKineticWeaponCondition> {
    Ok(java::JavaKineticWeaponCondition {
        max_duration_ticks: node.required("max_duration_ticks", non_negative_int)?,
        min_speed: node.optional("min_speed", float)?.unwrap_or(0.0),
        min_relative_speed: node.optional("min_relative_speed", float)?.unwrap_or(0.0),
    })
}

/// An item, a list of items or a tag
fn read_holders(node: &Node) -> MappingResult<Holders> {
    if let Ok(item) = node.required("items", identifier) {
        return Ok(Holders::of(item));
    }
    if let Ok(Some(items)) = node.optional_array("items", identifier) {
        return Holders::of_many(items)
            .map_err(|error| node.error("reading key \"items\"", &error.to_string()));
    }
    node.required("items", tag).map(Holders::of_tag)
}
