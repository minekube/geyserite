//! Custom items in the first format of mappings files, which are converted to the current API
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/item/ItemMappingsReader_v1.java

use std::path::Path;
use std::sync::Arc;

use geyserite_api::{
    CustomItemDefinition, CustomItemDefinitionBuilder, CustomRenderOffsets, Hand, Identifier,
    Offset, OffsetXYZ,
};
use serde_json::{Map, Value};

use crate::item::geyser_custom_item_data::to_definition;
use crate::item::{GeyserCustomItemData, GeyserCustomItemOptions};
use crate::registry::mappings::util::node_reader::{
    float, is_primitive, string, ReadResult,
};
use crate::registry::mappings::MappingsReader;

pub struct ItemMappingsReaderV1;

impl MappingsReader<Identifier, Arc<dyn CustomItemDefinition>> for ItemMappingsReaderV1 {
    fn read(
        &self,
        file: &Path,
        mappings: &Map<String, Value>,
        consumer: &mut dyn FnMut(Identifier, Arc<dyn CustomItemDefinition>),
    ) {
        for (key, entries) in mappings {
            for entry in entries.as_array().into_iter().flatten() {
                match read_entry(key, entry) {
                    Ok((vanilla_item, definition)) => consumer(vanilla_item, definition),
                    Err(error) => tracing::error!(
                        "Error in registering items for custom mapping file: {}: {error}",
                        file.display()
                    ),
                }
            }
        }
    }
}

fn read_entry(key: &str, entry: &Value) -> ReadResult<(Identifier, Arc<dyn CustomItemDefinition>)> {
    let vanilla_item = Identifier::parse(key).map_err(|error| format!("{key}: {error}"))?;
    let entry = entry.as_object().ok_or("Invalid item mappings entry")?;
    let name = entry.get("name").filter(|name| is_primitive(name)).map(string).transpose()?;
    let name = name.filter(|name| !name.is_empty()).ok_or("An item entry has no name")?;
    // Java stops the whole start on invalid values, which doesn't help anybody to find them
    read_item(&vanilla_item, name.clone(), entry)
        .map(|definition| (vanilla_item, definition))
        .map_err(|error| format!("Invalid item {name}: {error}"))
}

fn read_item(
    vanilla_item: &Identifier,
    name: String,
    entry: &Map<String, Value>,
) -> ReadResult<Arc<dyn CustomItemDefinition>> {
    let mut data = GeyserCustomItemData::builder();
    data.name(name).custom_item_options(Box::new(read_options(entry)?));

    // The next entries are optional
    if let Some(name) = optional(entry, "display_name", string)? {
        data.display_name(name);
    }
    if let Some(icon) = optional(entry, "icon", string)? {
        data.icon(icon);
    }
    if let Some(category) = optional(entry, "creative_category", old_int)? {
        data.creative_category(category);
    }
    data.creative_group(optional(entry, "creative_group", string)?);
    if let Some(allow_offhand) = optional(entry, "allow_offhand", old_boolean)? {
        data.allow_offhand(allow_offhand);
    }
    if let Some(display_handheld) = optional(entry, "display_handheld", old_boolean)? {
        data.display_handheld(display_handheld);
    }
    if let Some(size) = optional(entry, "texture_size", old_int)? {
        data.texture_size(size);
    }
    match entry.get("render_offsets") {
        None => {}
        Some(Value::Object(offsets)) => {
            data.render_offsets(Some(CustomRenderOffsets::new(
                read_hand(offsets, "main_hand")?,
                read_hand(offsets, "off_hand")?,
            )));
        }
        Some(_) => return Err("render_offsets must be an object".to_string()),
    }
    if let Some(Value::Array(tags)) = entry.get("tags") {
        data.tags(Some(tags.iter().map(string).collect::<Result<_, _>>()?));
    }

    let definition = to_definition(&data.build()?, vanilla_item.clone())?;
    Box::new(definition).build().map_err(|error| error.to_string())
}

fn read_options(entry: &Map<String, Value>) -> ReadResult<GeyserCustomItemOptions> {
    let mut options = GeyserCustomItemOptions::builder();
    let primitive = |key: &str| entry.get(key).filter(|value| is_primitive(value));
    if let Some(data) = primitive("custom_model_data") {
        options.custom_model_data(old_int(data)?);
    }
    if let Some(damage) = primitive("damage_predicate") {
        options.damage_predicate(old_int(damage)?);
    }
    if let Some(unbreakable) = primitive("unbreakable") {
        options.unbreakable(old_boolean(unbreakable)?);
    }
    if let Some(default) = primitive("default") {
        options.default_item(old_boolean(default)?);
    }
    Ok(options.build())
}

fn read_hand(offsets: &Map<String, Value>, hand: &str) -> ReadResult<Option<Hand>> {
    let Some(Value::Object(hand)) = offsets.get(hand) else { return Ok(None) };
    let perspective = |key: &str| {
        let Some(Value::Object(offset)) = hand.get(key) else { return Ok(None) };
        let xyz = |key: &str| {
            let Some(Value::Object(xyz)) = offset.get(key) else { return Ok(None) };
            match (xyz.get("x"), xyz.get("y"), xyz.get("z")) {
                (Some(x), Some(y), Some(z)) => {
                    Ok(Some(OffsetXYZ::new(float(x)?, float(y)?, float(z)?)))
                }
                _ => ReadResult::Ok(None),
            }
        };
        ReadResult::Ok(Some(Offset::new(xyz("position")?, xyz("rotation")?, xyz("scale")?)))
    };
    Ok(Some(Hand::new(perspective("first_person")?, perspective("third_person")?)))
}

fn optional<T>(
    entry: &Map<String, Value>,
    key: &str,
    reader: impl Fn(&Value) -> ReadResult<T>,
) -> ReadResult<Option<T>> {
    let Some(value) = entry.get(key) else { return Ok(None) };
    if !is_primitive(value) {
        return Err(format!("{key} must be a primitive"));
    }
    reader(value).map(Some).map_err(|error| format!("{key}: {error}"))
}

/// Ported from: `JsonPrimitive.getAsInt`, which cuts off decimals
fn old_int(value: &Value) -> ReadResult<i32> {
    match value {
        Value::Number(number) => Ok(number
            .as_i64()
            .or_else(|| number.as_f64().map(|number| number as i64))
            .unwrap_or_default() as i32),
        _ => {
            let text = string(value)?;
            text.parse().map_err(|_| format!("For input string: \"{text}\""))
        }
    }
}

/// Ported from: `JsonPrimitive.getAsBoolean`, where everything else than true is false
fn old_boolean(value: &Value) -> ReadResult<bool> {
    Ok(string(value)?.eq_ignore_ascii_case("true"))
}

#[cfg(test)]
mod tests {
    use geyserite_api::{
        CreativeCategory, ItemConditionPredicate, OldCustomItem, RangeDispatchProperty,
    };
    use serde_json::json;

    use super::*;
    use crate::item::GeyserRangeDispatchPredicate;

    fn read(mappings: Value) -> Vec<(String, Arc<dyn CustomItemDefinition>)> {
        let mut read = Vec::new();
        let file = Path::new("custom.json");
        ItemMappingsReaderV1.read(file, mappings.as_object().unwrap(), &mut |item, definition| {
            read.push((item.to_string(), definition));
        });
        read
    }

    #[test]
    fn every_option_is_read() {
        let read = read(json!({
            "minecraft:diamond_sword": [{
                "name": "Ruby_Sword",
                "display_name": "Ruby Sword",
                "icon": "ruby",
                "creative_category": 3,
                "creative_group": "itemGroup.name.sword",
                "allow_offhand": false,
                "display_handheld": true,
                "texture_size": 32,
                "render_offsets": {
                    "main_hand": {
                        "first_person": {
                            "position": { "x": 1, "y": 2.5, "z": -3 },
                            "scale": { "x": 1, "y": 1 }
                        }
                    }
                },
                "tags": ["my_pack:sharp"],
                "custom_model_data": 7,
                "damage_predicate": 1,
                "unbreakable": true
            }]
        }));
        let [(item, definition)] = read.as_slice() else { panic!("one item") };
        assert_eq!(item, "minecraft:diamond_sword");
        assert_eq!(definition.model().to_string(), "minecraft:diamond_sword");
        assert_eq!(definition.bedrock_identifier().to_string(), "geyser_custom:ruby_sword");
        assert_eq!(definition.display_name(), "Ruby Sword");
        let options = definition.bedrock_options();
        assert_eq!(definition.icon(), "ruby");
        assert_eq!(options.creative_category(), CreativeCategory::Equipment);
        assert_eq!(options.creative_group(), Some("itemGroup.name.sword"));
        assert!(!options.allow_offhand() && options.display_handheld());
        assert_eq!(options.tags().len(), 1);

        let position = Some(OffsetXYZ::new(1.0, 2.5, -3.0));
        let hand = Hand::new(Some(Offset::new(position, None, None)), None);
        let old_item = OldCustomItem {
            render_offsets: Some(CustomRenderOffsets::new(Some(hand), None)),
            texture_size: 32,
        };
        assert_eq!(definition.old_item(), Some(&old_item));

        let [data, damage, unbreakable] = definition.predicates() else { panic!("three") };
        let property = RangeDispatchProperty::CustomModelData;
        assert!(data.is_equal(&GeyserRangeDispatchPredicate::new(property, 7.0)));
        let expected = GeyserRangeDispatchPredicate::new(RangeDispatchProperty::Damage, 1.0);
        assert!(damage.is_equal(&GeyserRangeDispatchPredicate { normalized: true, ..expected }));
        assert!(unbreakable.is_equal(&ItemConditionPredicate::Unbreakable));
    }

    #[test]
    fn only_the_name_is_needed() {
        let read = read(json!({ "stick": [{ "name": "Wand", "unbreakable": false }] }));
        let definition = &read[0].1;
        assert_eq!(definition.display_name(), "Wand");
        assert_eq!(definition.icon(), "Wand");
        assert!(definition.bedrock_options().allow_offhand());
        assert_eq!(definition.old_item().unwrap().texture_size, 16);
        // A negated condition is never the same as another one
        let [breakable] = definition.predicates() else { panic!("one predicate") };
        assert!(!breakable.is_equal(&ItemConditionPredicate::Unbreakable));
    }

    #[test]
    fn invalid_entries_are_skipped() {
        let read = read(json!({
            "minecraft:stick": [
                "wand",
                { "custom_model_data": 1 },
                { "name": "" },
                { "name": "my wand" },
                { "name": "wand", "creative_category": 9 },
                { "name": "wand", "icon": ["wand"] },
                { "name": "wand" }
            ],
            "minecraft:bow": { "name": "bow" }
        }));
        assert_eq!(read.len(), 1);
    }
}
