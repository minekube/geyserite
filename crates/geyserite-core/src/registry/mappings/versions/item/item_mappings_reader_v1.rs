//! Legacy custom item mapping format v1 reader.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/item/ItemMappingsReader_v1.java

use std::path::Path;

use geyserite_api::{CustomItemDefinition, Identifier};
use serde_json::{Map, Value};

use crate::{item::custom_v2::GeyserCustomItemDefinitionBuilder, registry::mappings::MappingsReader};
use geyserite_api::CustomItemDefinitionBuilder;

/// V1 was converted by Java into a v2 legacy definition. The adapter performs
/// that same conversion before using the common definition reader.
pub struct ItemMappingsReaderV1;
impl MappingsReader<Identifier, std::sync::Arc<dyn CustomItemDefinition>> for ItemMappingsReaderV1 {
    fn read(&self, file: &Path, mappings: &Map<String, Value>, consumer: &mut dyn FnMut(Identifier, std::sync::Arc<dyn CustomItemDefinition>)) {
        for (vanilla_name, entries) in mappings {
            let Ok(vanilla) = Identifier::parse(vanilla_name) else { continue };
            let Some(entries) = entries.as_array() else { continue };
            for entry in entries {
                let Some(entry) = entry.as_object() else {
                    tracing::error!(
                        "Error in registering items for custom mapping file: {}: Invalid item mappings entry",
                        file.display()
                    );
                    continue;
                };
                let Some(name) = entry.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) else {
                    tracing::error!(
                        "Error in registering items for custom mapping file: {}: An item entry has no name",
                        file.display()
                    );
                    continue;
                };
                let Ok(name) = Identifier::parse(name) else {
                    tracing::error!(
                        "Error in registering items for custom mapping file: {}: Invalid item name {name}",
                        file.display()
                    );
                    continue;
                };
                let mut builder = GeyserCustomItemDefinitionBuilder::new(name, vanilla.clone());
                if let Some(custom_model_data) = entry.get("custom_model_data").and_then(Value::as_i64) {
                    let custom_model_data = custom_model_data as f32;
                    builder.predicate(std::sync::Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| context.custom_model_data_float(0) >= custom_model_data));
                }
                if let Some(display_name) = entry.get("display_name").and_then(Value::as_str) { builder.display_name(display_name.to_owned()); }
                match Box::new(builder).build() {
                    Ok(definition) => consumer(vanilla.clone(), definition),
                    Err(error) => tracing::error!(
                        "Error in registering items for custom mapping file: {}: {error}",
                        file.display()
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_reader_emits_definition_for_valid_entry() {
        let mappings = serde_json::json!({
            "minecraft:stick": [{"name": "example:wand", "custom_model_data": 1234, "display_name": "Wand"}]
        })
        .as_object()
        .unwrap()
        .clone();
        let mut values = Vec::new();
        ItemMappingsReaderV1.read(Path::new("custom.json"), &mappings, &mut |identifier, definition| {
            values.push((identifier, definition))
        });
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].0.to_string(), "minecraft:stick");
        assert_eq!(values[0].1.bedrock_identifier().to_string(), "example:wand");
    }

    #[test]
    fn v1_reader_skips_entry_missing_name_without_panicking() {
        let mappings = serde_json::json!({
            "minecraft:stick": [{"custom_model_data": 1234}]
        })
        .as_object()
        .unwrap()
        .clone();
        let mut values = Vec::new();
        ItemMappingsReaderV1.read(Path::new("custom.json"), &mappings, &mut |identifier, definition| {
            values.push((identifier, definition))
        });
        assert!(values.is_empty());
    }

    #[test]
    fn v1_reader_skips_non_object_entry_without_panicking() {
        let mappings = serde_json::json!({
            "minecraft:stick": ["not an object"]
        })
        .as_object()
        .unwrap()
        .clone();
        let mut values = Vec::new();
        ItemMappingsReaderV1.read(Path::new("custom.json"), &mappings, &mut |identifier, definition| {
            values.push((identifier, definition))
        });
        assert!(values.is_empty());
    }
}
