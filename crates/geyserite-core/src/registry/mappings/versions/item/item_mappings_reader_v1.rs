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
    fn read(&self, _file: &Path, mappings: &Map<String, Value>, consumer: &mut dyn FnMut(Identifier, std::sync::Arc<dyn CustomItemDefinition>)) {
        for (vanilla_name, entries) in mappings {
            let Ok(vanilla) = Identifier::parse(vanilla_name) else { continue };
            let Some(entries) = entries.as_array() else { continue };
            for entry in entries {
                let Some(entry) = entry.as_object() else { continue };
                let Some(name) = entry.get("name").and_then(Value::as_str) else { continue };
                let Ok(name) = Identifier::parse(name) else { continue };
                let mut builder = GeyserCustomItemDefinitionBuilder::new(name, vanilla.clone());
                if let Some(custom_model_data) = entry.get("custom_model_data").and_then(Value::as_i64) {
                    let custom_model_data = custom_model_data as f32;
                    builder.predicate(std::sync::Arc::new(move |context: &dyn geyserite_api::ItemPredicateContext| context.custom_model_data_float(0) >= custom_model_data));
                }
                if let Some(display_name) = entry.get("display_name").and_then(Value::as_str) { builder.display_name(display_name.to_owned()); }
                if let Ok(definition) = Box::new(builder).build() { consumer(vanilla.clone(), definition); }
            }
        }
    }
}
