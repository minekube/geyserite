//! JSON custom item v2 definition readers.
//!
//! Ported from:
//! - org/geysermc/geyser/registry/mappings/definition/ItemDefinitionReaders.java
//! - org/geysermc/geyser/registry/mappings/definition/SingleDefinitionReader.java
//! - org/geysermc/geyser/registry/mappings/definition/GroupDefinitionReader.java
//! - org/geysermc/geyser/registry/mappings/definition/LegacyDefinitionReader.java

use std::sync::Arc;

use geyserite_api::{
    add_component, item::custom::v2::component::{geyser, java},
    CreativeCategory, CustomItemBedrockOptionsBuilder, CustomItemDefinition,
    CustomItemDefinitionBuilder, Identifier, ItemPredicateRef, PredicateStrategy,
};
use serde_json::{Map, Value};

use crate::item::custom_v2::{
    GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder,
};
use crate::item::custom_v2_predicates::{
    GeyserChargeTypePredicate, GeyserFlagPredicate, GeyserHasComponentPredicate,
    GeyserRangeDispatchPredicate, GeyserStringPredicate, GeyserTrimMaterialPredicate,
};

type ReadResult<T> = Result<T, String>;

pub fn read_definition(
    data: &Value,
    vanilla_item: Identifier,
    parent_model: Option<Identifier>,
) -> ReadResult<Vec<Arc<dyn CustomItemDefinition>>> {
    let object = data.as_object().ok_or("item definition must be an object")?;
    match object.get("type").and_then(Value::as_str).unwrap_or("definition") {
        "definition" => read_single(object, parent_model),
        "group" => read_group(object, vanilla_item, parent_model),
        "legacy" => read_legacy(object, vanilla_item),
        kind => Err(format!("unknown item definition type {kind}")),
    }
}

fn read_group(object: &Map<String, Value>, vanilla_item: Identifier, parent_model: Option<Identifier>) -> ReadResult<Vec<Arc<dyn CustomItemDefinition>>> {
    let model = optional_identifier(object, "model")?.or(parent_model);
    let definitions = object.get("definitions").and_then(Value::as_array).ok_or("group definition requires definitions array")?;
    let mut result = Vec::new();
    for definition in definitions { result.extend(read_definition(definition, vanilla_item.clone(), model.clone())?); }
    Ok(result)
}

fn read_single(object: &Map<String, Value>, parent_model: Option<Identifier>) -> ReadResult<Vec<Arc<dyn CustomItemDefinition>>> {
    let bedrock_identifier = required_identifier(object, "name")?;
    let model = optional_identifier(object, "model")?.or(parent_model).ok_or("item definition has no model")?;
    let mut builder = GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, model);
    read_base(&mut builder, object)?;
    Ok(vec![Box::new(builder).build().map_err(|error| error.to_string())?])
}

fn read_legacy(object: &Map<String, Value>, vanilla_item: Identifier) -> ReadResult<Vec<Arc<dyn CustomItemDefinition>>> {
    let bedrock_identifier = required_identifier(object, "name")?;
    let custom_model_data = required_i32(object, "custom_model_data")?;
    let mut builder = GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, vanilla_item);
    builder.predicate(Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| context.custom_model_data_float(0) >= custom_model_data as f32));
    read_base(&mut builder, object)?;
    Ok(vec![Box::new(builder).build().map_err(|error| error.to_string())?])
}

fn read_base(builder: &mut GeyserCustomItemDefinitionBuilder, object: &Map<String, Value>) -> ReadResult<()> {
    if let Some(name) = object.get("display_name").and_then(Value::as_str) { builder.display_name(name.to_owned()); }
    if let Some(priority) = object.get("priority") { builder.priority(value_i32(priority, "priority")?); }
    if let Some(strategy) = object.get("predicate_strategy").and_then(Value::as_str) {
        builder.predicate_strategy(match strategy { "and" => PredicateStrategy::And, "or" => PredicateStrategy::Or, other => return Err(format!("unknown predicate strategy {other}")) });
    }
    if let Some(predicates) = object.get("predicate") { read_predicates(builder, predicates)?; }
    if let Some(options) = object.get("bedrock_options") { read_bedrock_options(builder, options)?; }
    if let Some(components) = object.get("components") {
        let components = components.as_object().ok_or("components must be an object")?;
        for (name, value) in components { read_component(builder, name, value)?; }
    }
    Ok(())
}

fn read_predicates(builder: &mut GeyserCustomItemDefinitionBuilder, value: &Value) -> ReadResult<()> {
    match value {
        Value::Object(object) => read_predicate(builder, object),
        Value::Array(values) => values.iter().try_for_each(|value| read_predicate(builder, value.as_object().ok_or("predicate must be an object")?)),
        _ => Err("predicate must be an object or array".into()),
    }
}

fn read_predicate(builder: &mut GeyserCustomItemDefinitionBuilder, object: &Map<String, Value>) -> ReadResult<()> {
    let kind = required_str(object, "type")?;
    let property = required_str(object, "property")?;
    let expected = object.get("expected").and_then(Value::as_bool).unwrap_or(true);
    let predicate: ItemPredicateRef = match kind {
        "condition" => match property {
            "broken" => Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| (!context.unbreakable() && context.max_damage() > 0 && context.damage() >= context.max_damage() - 1) == expected),
            "damaged" => Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| (!context.unbreakable() && context.max_damage() > 0 && context.damage() >= 0) == expected),
            "fishing_rod_cast" => Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| context.has_fishing_rod_cast() == expected),
            "custom_model_data" => {
                let index = non_negative_index(object, "index")?;
                Arc::new(GeyserFlagPredicate { index, negated: !expected })
            }
            "has_component" => {
                let component = required_identifier(object, "component")?;
                Arc::new(GeyserHasComponentPredicate { component, negated: !expected })
            }
            other => return Err(format!("unknown condition property {other}")),
        },
        "match" => match property {
            "custom_model_data" => {
                let index = non_negative_index(object, "index")?;
                let string = object.get("value").and_then(Value::as_str).map(ToOwned::to_owned);
                Arc::new(GeyserStringPredicate { string, index, negated: false })
            }
            "trim_material" => {
                let trim_material = required_identifier_value(object)?;
                Arc::new(GeyserTrimMaterialPredicate { trim_material, negated: false })
            }
            "charge_type" => {
                let charge_type = match required_str(object, "value")? {
                    "arrow" => geyserite_api::ChargeType::Arrow,
                    "rocket" => geyserite_api::ChargeType::Rocket,
                    other => return Err(format!("unknown charge type {other}")),
                };
                Arc::new(GeyserChargeTypePredicate { charge_type, negated: false })
            }
            other => return Err(format!("unknown match property {other}")),
        },
        "range_dispatch" => {
            let scale = object.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
            if scale == 0.0 { return Err("range dispatch scale cannot be zero".into()); }
            let threshold = object.get("threshold").and_then(Value::as_f64).ok_or("range dispatch requires numeric threshold")? / scale;
            let index = non_negative_index(object, "index")?;
            let normalized = object.get("normalize").and_then(Value::as_bool).unwrap_or(false);
            match property {
                "damage" => Arc::new(GeyserRangeDispatchPredicate { property: geyserite_api::RangeDispatchProperty::Damage, threshold: if normalized { threshold } else { threshold as i32 as f64 }, index: 0, normalized, negated: false }),
                "count" => Arc::new(GeyserRangeDispatchPredicate { property: geyserite_api::RangeDispatchProperty::Count, threshold: if normalized { threshold } else { threshold as i32 as f64 }, index: 0, normalized, negated: false }),
                "bundle_fullness" => Arc::new(GeyserRangeDispatchPredicate { property: geyserite_api::RangeDispatchProperty::BundleFullness, threshold, index: 0, normalized: false, negated: false }),
                "custom_model_data" => Arc::new(GeyserRangeDispatchPredicate { property: geyserite_api::RangeDispatchProperty::CustomModelData, threshold, index, normalized: false, negated: false }),
                other => return Err(format!("unknown range dispatch property {other}")),
            }
        }
        other => return Err(format!("unknown predicate type {other}")),
    };
    builder.predicate(predicate); Ok(())
}

fn read_bedrock_options(builder: &mut GeyserCustomItemDefinitionBuilder, value: &Value) -> ReadResult<()> {
    let object = value.as_object().ok_or("bedrock_options must be an object")?;
    let mut options = GeyserCustomItemBedrockOptionsBuilder::default();
    if let Some(icon) = object.get("icon") { options.icon(Some(value_string(icon, "icon")?)); }
    if let Some(value) = object.get("allow_offhand") { options.allow_offhand(value.as_bool().ok_or("allow_offhand must be boolean")?); }
    if let Some(value) = object.get("display_handheld") { options.display_handheld(value.as_bool().ok_or("display_handheld must be boolean")?); }
    if let Some(value) = object.get("protection_value") { options.protection_value(value_i32(value, "protection_value")?); }
    if let Some(value) = object.get("creative_category") { options.creative_category(CreativeCategory::from_name(value.as_str().ok_or("creative_category must be string")?).ok_or("unknown creative category")?); }
    if let Some(value) = object.get("creative_group") { options.creative_group(Some(value_string(value, "creative_group")?)); }
    if let Some(values) = object.get("tags") { for value in values.as_array().ok_or("tags must be array")? { options.tag(Identifier::parse(value.as_str().ok_or("tag must be string")?).map_err(|e| e.to_string())?)?; } }
    builder.bedrock_options(Box::new(options)); Ok(())
}

fn read_component(builder: &mut GeyserCustomItemDefinitionBuilder, name: &str, value: &Value) -> ReadResult<()> {
    if let Some(name) = name.strip_prefix('!') { return builder.remove_component(Identifier::parse(name).map_err(|error| error.to_string())?); }
    match name {
        "minecraft:max_damage" => add_component(builder, &java::max_damage(), value_i32(value, name)?),
        "minecraft:max_stack_size" => add_component(builder, &java::max_stack_size(), value_i32(value, name)?),
        "minecraft:enchantable" => { let value = value.as_i64().or_else(|| value.get("value").and_then(Value::as_i64)).ok_or("enchantable must be int or object value")? as i32; add_component(builder, &java::enchantable(), value) }
        "minecraft:enchantment_glint_override" => add_component(builder, &java::enchantment_glint_override(), value.as_bool().ok_or("glint override must be boolean")?),
        "minecraft:piercing_weapon" => add_component(builder, &java::piercing_weapon(), java::JavaPiercingWeapon),
        "minecraft:consumable" => { let object = value.as_object().ok_or("consumable must be object")?; let seconds = object.get("consume_seconds").and_then(Value::as_f64).unwrap_or(1.6) as f32; let animation = parse_animation(object.get("animation").and_then(Value::as_str).unwrap_or("eat"))?; add_component(builder, &java::consumable(), java::JavaConsumable::new(seconds, animation).map_err(str::to_owned)?) }
        "minecraft:equippable" => { let slot = match required_str(value.as_object().ok_or("equippable must be object")?, "slot")? { "head" => java::EquipmentSlot::Head, "chest" => java::EquipmentSlot::Chest, "legs" => java::EquipmentSlot::Legs, "feet" => java::EquipmentSlot::Feet, "body" => java::EquipmentSlot::Body, "saddle" => java::EquipmentSlot::Saddle, other => return Err(format!("unknown equipment slot {other}")) }; add_component(builder, &java::equippable(), java::JavaEquippable { slot }) }
        "minecraft:food" => { let object = value.as_object().ok_or("food must be object")?; add_component(builder, &java::food(), java::JavaFoodProperties::new(object.get("nutrition").map(|v| value_i32(v, "nutrition")).transpose()?.unwrap_or(0), object.get("saturation").and_then(Value::as_f64).unwrap_or(0.0) as f32, object.get("can_always_eat").and_then(Value::as_bool).unwrap_or(false)).map_err(str::to_owned)?) }
        "minecraft:use_cooldown" => { let object = value.as_object().ok_or("use cooldown must be object")?; let group = object.get("cooldown_group").and_then(Value::as_str).map(Identifier::parse).transpose().map_err(|e| e.to_string())?; add_component(builder, &java::use_cooldown(), java::JavaUseCooldown::new(object.get("seconds").and_then(Value::as_f64).ok_or("use cooldown requires seconds")? as f32, group).map_err(str::to_owned)?) }
        "minecraft:tool" => { let object = value.as_object().ok_or("tool must be object")?; add_component(builder, &java::tool(), java::JavaTool { rules: Vec::new(), default_mining_speed: 0.0, can_destroy_blocks_in_creative: object.get("can_destroy_blocks_in_creative").and_then(Value::as_bool).unwrap_or(true) }) }
        "minecraft:attack_range" => { let object = value.as_object().ok_or("attack range must be object")?; add_component(builder, &java::attack_range(), java::JavaAttackRange::new(number(object,"min_reach",0.0)?, number(object,"max_reach",3.0)?, number(object,"min_creative_reach",0.0)?, number(object,"max_creative_reach",5.0)?, number(object,"hitbox_margin",0.3)?).map_err(str::to_owned)?) }
        "minecraft:kinetic_weapon" => { let object = value.as_object().ok_or("kinetic weapon must be object")?; let condition = object.get("dismount_conditions").map(|value| { let condition = value.as_object().ok_or("dismount conditions must be object")?; java::JavaKineticWeaponCondition::new(value_i32(condition.get("max_duration_ticks").ok_or("missing max_duration_ticks")?, "max_duration_ticks")?, number(condition,"min_speed",0.0)?, number(condition,"min_relative_speed",0.0)?).map_err(str::to_owned) }).transpose()?; add_component(builder, &java::kinetic_weapon(), java::JavaKineticWeapon::new(object.get("delay_ticks").map(|value| value_i32(value,"delay_ticks")).transpose()?.unwrap_or(0), condition).map_err(str::to_owned)?) }
        "minecraft:swing_animation" => { let duration = value.as_object().and_then(|o| o.get("duration")).map(|v| value_i32(v,"duration")).transpose()?.unwrap_or(6); add_component(builder, &java::swing_animation(), java::JavaSwingAnimation::new(duration).map_err(str::to_owned)?) }
        "minecraft:use_effects" => { let speed = value.as_object().and_then(|o| o.get("speed_multiplier")).and_then(Value::as_f64).unwrap_or(0.2) as f32; add_component(builder, &java::use_effects(), java::JavaUseEffects::new(speed).map_err(str::to_owned)?) }
        "geysermc:chargeable" => add_component(builder, &geyser::chargeable(), geyser::GeyserChargeable::new(0.0, false, Vec::new()).map_err(str::to_owned)?),
        "geysermc:attack_damage" => add_component(builder, &geyser::attack_damage(), value_i32(value, name)?),
        "geysermc:block_placer" | "geysermc:throwable" | "geysermc:projectile" | "geysermc:entity_placer" | "minecraft:repairable" => Err(format!("component {name} requires non-vanilla or holder support and cannot be used in a vanilla definition")),
        _ => Err(format!("unknown data component {name}")),
    }.map_err(|error| error.to_string())
}

fn parse_animation(value: &str) -> ReadResult<java::ConsumeAnimation> { Ok(match value { "none" => java::ConsumeAnimation::None, "eat" => java::ConsumeAnimation::Eat, "drink" => java::ConsumeAnimation::Drink, "block" => java::ConsumeAnimation::Block, "bow" => java::ConsumeAnimation::Bow, "spear" => java::ConsumeAnimation::Spear, "crossbow" => java::ConsumeAnimation::Crossbow, "spyglass" => java::ConsumeAnimation::Spyglass, "brush" => java::ConsumeAnimation::Brush, _ => return Err(format!("unknown consume animation {value}")) }) }
fn number(object: &Map<String, Value>, key: &str, fallback: f32) -> ReadResult<f32> { Ok(object.get(key).map(|value| value.as_f64().ok_or_else(|| format!("{key} must be number")).map(|value| value as f32)).transpose()?.unwrap_or(fallback)) }
fn optional_identifier(object: &Map<String, Value>, key: &str) -> ReadResult<Option<Identifier>> { object.get(key).map(|value| Identifier::parse(value.as_str().ok_or_else(|| format!("{key} must be string"))?).map_err(|error| error.to_string())).transpose() }
fn required_identifier(object: &Map<String, Value>, key: &str) -> ReadResult<Identifier> { optional_identifier(object, key)?.ok_or_else(|| format!("missing {key}")) }
fn required_str<'a>(object: &'a Map<String, Value>, key: &str) -> ReadResult<&'a str> { object.get(key).and_then(Value::as_str).ok_or_else(|| format!("missing or invalid {key}")) }
fn value_i32(value: &Value, key: &str) -> ReadResult<i32> { value.as_i64().and_then(|value| i32::try_from(value).ok()).ok_or_else(|| format!("{key} must be integer")) }
fn required_i32(object: &Map<String, Value>, key: &str) -> ReadResult<i32> { object.get(key).ok_or_else(|| format!("missing {key}")).and_then(|value| value_i32(value, key)) }
fn value_string(value: &Value, key: &str) -> ReadResult<String> { value.as_str().filter(|value| !value.is_empty()).map(ToOwned::to_owned).ok_or_else(|| format!("{key} must be non-empty string")) }
fn non_negative_index(object: &Map<String, Value>, key: &str) -> ReadResult<usize> {
    match object.get(key) {
        Some(value) => usize::try_from(value_i32(value, key)?).map_err(|_| format!("{key} must be non-negative")),
        None => Ok(0),
    }
}
fn required_identifier_value(object: &Map<String, Value>) -> ReadResult<Identifier> {
    Identifier::parse(required_str(object, "value")?).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Context {
        float: f32,
        string: Option<String>,
    }
    impl geyserite_api::MinecraftPredicateContext for Context {
        fn dimension(&self) -> &Identifier { panic!("item mapping predicates do not query dimension") }
    }
    impl geyserite_api::ItemPredicateContext for Context {
        fn count(&self) -> i32 { 1 }
        fn max_stack_size(&self) -> i32 { 64 }
        fn damage(&self) -> i32 { 0 }
        fn max_damage(&self) -> i32 { 0 }
        fn has_fishing_rod_cast(&self) -> bool { false }
        fn unbreakable(&self) -> bool { false }
        fn bundle_fullness(&self) -> f32 { 0.0 }
        fn trim_material(&self) -> Option<&Identifier> { None }
        fn charged_projectiles(&self) -> &[geyserite_api::ChargedProjectile] { &[] }
        fn components(&self) -> &[Identifier] { &[] }
        fn custom_model_data_flag(&self, _: usize) -> bool { false }
        fn custom_model_data_string(&self, _: usize) -> Option<&str> { self.string.as_deref() }
        fn custom_model_data_float(&self, _: usize) -> f32 { self.float }
    }

    #[test]
    fn v2_single_definition_preserves_components_and_predicate() {
        let data: Value = serde_json::json!({"name":"example:wand", "model":"example:wand", "predicate":{"type":"range_dispatch","property":"custom_model_data","threshold":2}, "components":{"minecraft:max_stack_size":1,"minecraft:food":{"nutrition":3,"saturation":1.5}}});
        let result = read_definition(&data, Identifier::parse("minecraft:stick").unwrap(), None).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].bedrock_identifier().to_string(), "example:wand");
        assert!(result[0].components().get(&java::food()).is_some());
    }

    #[test]
    fn predicates_use_java_value_keys_and_range_scale() {
        let data: Value = serde_json::json!({
            "name":"example:wand", "model":"example:wand",
            "predicate":[
                {"type":"match", "property":"custom_model_data", "index":1, "value":"selected"},
                {"type":"range_dispatch", "property":"custom_model_data", "index":0, "threshold":8.0, "scale":2.0}
            ]
        });
        let definition = read_definition(&data, Identifier::parse("minecraft:stick").unwrap(), None).unwrap().remove(0);
        let matching = Context { float: 4.0, string: Some("selected".into()) };
        assert!(definition.predicates().iter().all(|predicate| predicate.test(&matching)));
        let below_threshold = Context { float: 3.9, string: Some("selected".into()) };
        assert!(!definition.predicates().iter().all(|predicate| predicate.test(&below_threshold)));
    }
}
