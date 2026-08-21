//! JSON custom item v2 definition readers.
//!
//! Ported from:
//! - org/geysermc/geyser/registry/mappings/definition/ItemDefinitionReaders.java
//! - org/geysermc/geyser/registry/mappings/definition/SingleDefinitionReader.java
//! - org/geysermc/geyser/registry/mappings/definition/GroupDefinitionReader.java
//! - org/geysermc/geyser/registry/mappings/definition/LegacyDefinitionReader.java

use std::sync::Arc;

use geyserite_api::{
    add_component, item::custom::v2::component::java,
    CreativeCategory, CustomItemBedrockOptionsBuilder, CustomItemDefinition, Holders,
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
        "minecraft:consumable" => { let object = value.as_object().ok_or("consumable must be object")?; let seconds = positive_number(object, "consume_seconds", 1.6)?; let animation = parse_animation(object.get("animation").map(|v| value_string(v, "animation")).transpose()?.as_deref().unwrap_or("eat"))?; add_component(builder, &java::consumable(), java::JavaConsumable::new(seconds, animation).map_err(str::to_owned)?) }
        "minecraft:equippable" => { let slot = match required_str(value.as_object().ok_or("equippable must be object")?, "slot")? { "head" => java::EquipmentSlot::Head, "chest" => java::EquipmentSlot::Chest, "legs" => java::EquipmentSlot::Legs, "feet" => java::EquipmentSlot::Feet, "body" => java::EquipmentSlot::Body, "saddle" => java::EquipmentSlot::Saddle, other => return Err(format!("unknown equipment slot {other}")) }; add_component(builder, &java::equippable(), java::JavaEquippable { slot }) }
        "minecraft:food" => { let object = value.as_object().ok_or("food must be object")?; let nutrition = object.get("nutrition").map(|v| non_negative_i32(v, "nutrition")).transpose()?.unwrap_or(0); let saturation = non_negative_number(object, "saturation", 0.0)?; let can_always_eat = object.get("can_always_eat").map(|value| value.as_bool().ok_or("can_always_eat must be boolean")).transpose()?.unwrap_or(false); add_component(builder, &java::food(), java::JavaFoodProperties::new(nutrition, saturation, can_always_eat).map_err(str::to_owned)?) }
        "minecraft:use_cooldown" => { let object = value.as_object().ok_or("use cooldown must be object")?; let group = match object.get("cooldown_group") { Some(value) => Some(Identifier::parse(&value_string(value, "cooldown_group")?).map_err(|error| error.to_string())?), None => None }; add_component(builder, &java::use_cooldown(), java::JavaUseCooldown::new(required_positive_number(object, "seconds")?, group).map_err(str::to_owned)?) }
        "minecraft:tool" => { let object = value.as_object().ok_or("tool must be object")?; let can_destroy_blocks_in_creative = object.get("can_destroy_blocks_in_creative").map(|value| value.as_bool().ok_or("can_destroy_blocks_in_creative must be boolean")).transpose()?.unwrap_or(true); add_component(builder, &java::tool(), java::JavaTool { rules: Vec::new(), default_mining_speed: 0.0, can_destroy_blocks_in_creative }) }
        "minecraft:repairable" => add_component(builder, &java::repairable(), java::JavaRepairable { items: read_repairable(value)? }),
        "minecraft:attack_range" => { let object = value.as_object().ok_or("attack range must be object")?; add_component(builder, &java::attack_range(), java::JavaAttackRange::new(bounded_number(object,"min_reach",0.0,0.0,64.0)?, bounded_number(object,"max_reach",3.0,0.0,64.0)?, bounded_number(object,"min_creative_reach",0.0,0.0,64.0)?, bounded_number(object,"max_creative_reach",5.0,0.0,64.0)?, bounded_number(object,"hitbox_margin",0.3,0.0,1.0)?).map_err(str::to_owned)?) }
        "minecraft:kinetic_weapon" => { let object = value.as_object().ok_or("kinetic weapon must be object")?; let condition = object.get("dismount_conditions").map(|value| { let condition = value.as_object().ok_or("dismount conditions must be object")?; java::JavaKineticWeaponCondition::new(value_i32(condition.get("max_duration_ticks").ok_or("missing max_duration_ticks")?, "max_duration_ticks")?, number(condition,"min_speed",0.0)?, number(condition,"min_relative_speed",0.0)?).map_err(str::to_owned) }).transpose()?; add_component(builder, &java::kinetic_weapon(), java::JavaKineticWeapon::new(object.get("delay_ticks").map(|value| value_i32(value,"delay_ticks")).transpose()?.unwrap_or(0), condition).map_err(str::to_owned)?) }
        "minecraft:swing_animation" => { let object = value.as_object().ok_or("swing animation must be object")?; let duration = object.get("duration").map(|v| positive_i32(v,"duration")).transpose()?.unwrap_or(6); add_component(builder, &java::swing_animation(), java::JavaSwingAnimation::new(duration).map_err(str::to_owned)?) }
        "minecraft:use_effects" => { let object = value.as_object().ok_or("use effects must be object")?; let speed = bounded_number(object, "speed_multiplier", 0.2, 0.0, 1.0)?; add_component(builder, &java::use_effects(), java::JavaUseEffects::new(speed).map_err(str::to_owned)?) }
        _ => Err(format!("unknown data component {name}")),
    }.map_err(|error| error.to_string())
}

fn parse_animation(value: &str) -> ReadResult<java::ConsumeAnimation> { Ok(match value { "none" => java::ConsumeAnimation::None, "eat" => java::ConsumeAnimation::Eat, "drink" => java::ConsumeAnimation::Drink, "block" => java::ConsumeAnimation::Block, "bow" => java::ConsumeAnimation::Bow, "spear" => java::ConsumeAnimation::Spear, "crossbow" => java::ConsumeAnimation::Crossbow, "spyglass" => java::ConsumeAnimation::Spyglass, "brush" => java::ConsumeAnimation::Brush, _ => return Err(format!("unknown consume animation {value}")) }) }
fn number(object: &Map<String, Value>, key: &str, fallback: f32) -> ReadResult<f32> { Ok(object.get(key).map(|value| value.as_f64().ok_or_else(|| format!("{key} must be number")).map(|value| value as f32)).transpose()?.unwrap_or(fallback)) }
fn bounded_number(object: &Map<String, Value>, key: &str, fallback: f32, min: f32, max: f32) -> ReadResult<f32> { let value = number(object, key, fallback)?; if !(min..=max).contains(&value) { Err(format!("{key} must be in range [{min}, {max}]")) } else { Ok(value) } }
fn non_negative_number(object: &Map<String, Value>, key: &str, fallback: f32) -> ReadResult<f32> { let value = number(object, key, fallback)?; if value < 0.0 { Err(format!("{key} must be non-negative")) } else { Ok(value) } }
fn positive_number(object: &Map<String, Value>, key: &str, fallback: f32) -> ReadResult<f32> { let value = number(object, key, fallback)?; if value <= 0.0 { Err(format!("{key} must be positive")) } else { Ok(value) } }
fn required_positive_number(object: &Map<String, Value>, key: &str) -> ReadResult<f32> { if !object.contains_key(key) { return Err(format!("missing {key}")); } positive_number(object, key, 0.0) }
fn optional_identifier(object: &Map<String, Value>, key: &str) -> ReadResult<Option<Identifier>> { object.get(key).map(|value| Identifier::parse(value.as_str().ok_or_else(|| format!("{key} must be string"))?).map_err(|error| error.to_string())).transpose() }
fn required_identifier(object: &Map<String, Value>, key: &str) -> ReadResult<Identifier> { optional_identifier(object, key)?.ok_or_else(|| format!("missing {key}")) }
fn required_str<'a>(object: &'a Map<String, Value>, key: &str) -> ReadResult<&'a str> { object.get(key).and_then(Value::as_str).ok_or_else(|| format!("missing or invalid {key}")) }
fn value_i32(value: &Value, key: &str) -> ReadResult<i32> { value.as_i64().and_then(|value| i32::try_from(value).ok()).ok_or_else(|| format!("{key} must be integer")) }
fn non_negative_i32(value: &Value, key: &str) -> ReadResult<i32> { let value = value_i32(value, key)?; if value < 0 { Err(format!("{key} must be non-negative")) } else { Ok(value) } }
fn positive_i32(value: &Value, key: &str) -> ReadResult<i32> { let value = value_i32(value, key)?; if value <= 0 { Err(format!("{key} must be positive")) } else { Ok(value) } }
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

/// Exact `RepairableReader` shape: a single direct item, a direct-item array, or one `#tag`.
/// Holder invariants are enforced by the shared API type before the component enters conversion.
fn read_repairable(value: &Value) -> ReadResult<Holders> {
    let object = value.as_object().ok_or("repairable must be object")?;
    let items = object.get("items").ok_or("repairable requires items")?;
    match items {
        Value::String(item) if item.starts_with('#') => Ok(Holders::of_tag(Identifier::parse(&item[1..]).map_err(|error| error.to_string())?)),
        Value::String(item) => Ok(Holders::of(Identifier::parse(item).map_err(|error| error.to_string())?)),
        Value::Array(items) => Holders::of_many(items.iter().map(|item| {
            Identifier::parse(item.as_str().ok_or("repairable items must be strings")?)
                .map_err(|error| error.to_string())
        }).collect::<ReadResult<Vec<_>>>()?).map_err(|error| error.to_string()),
        _ => Err("repairable items must be a string or array".into()),
    }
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

    #[test]
    fn repairable_reader_accepts_direct_entries_and_a_single_tag() {
        let direct: Value = serde_json::json!({
            "name":"example:tool", "model":"example:tool",
            "components":{"minecraft:repairable":{"items":["minecraft:iron_ingot", "minecraft:gold_ingot"]}}
        });
        let definition = read_definition(&direct, Identifier::parse("minecraft:stick").unwrap(), None)
            .unwrap().remove(0);
        assert!(matches!(
            definition.components().get(&java::repairable()).unwrap().items,
            Holders::Entries(ref items) if items.len() == 2
        ));

        let tag: Value = serde_json::json!({
            "name":"example:tag_tool", "model":"example:tag_tool",
            "components":{"minecraft:repairable":{"items":"#minecraft:repairs_iron_armor"}}
        });
        let definition = read_definition(&tag, Identifier::parse("minecraft:stick").unwrap(), None)
            .unwrap().remove(0);
        assert!(matches!(
            definition.components().get(&java::repairable()).unwrap().items,
            Holders::Tag(ref tag) if tag.to_string() == "minecraft:repairs_iron_armor"
        ));
    }

    #[test]
    fn component_readers_reject_java_out_of_range_values() {
        let invalid: Value = serde_json::json!({
            "name":"example:invalid", "model":"example:invalid",
            "components":{"minecraft:attack_range":{"max_reach":65.0}}
        });
        assert!(read_definition(&invalid, Identifier::parse("minecraft:stick").unwrap(), None).is_err());
    }
}
