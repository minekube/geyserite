//! Custom item mapping format v2 reader.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/item/ItemMappingsReader_v2.java

use std::path::Path;

use geyserite_api::{CustomItemDefinition, Identifier};
use serde_json::{Map, Value};

use crate::registry::mappings::{item_definition_reader::read_definition, MappingsReader};

pub struct ItemMappingsReaderV2;

impl MappingsReader<Identifier, std::sync::Arc<dyn CustomItemDefinition>> for ItemMappingsReaderV2 {
    fn read(&self, _file: &Path, mappings: &Map<String, Value>, consumer: &mut dyn FnMut(Identifier, std::sync::Arc<dyn CustomItemDefinition>)) {
        for (vanilla_name, definitions) in mappings {
            let vanilla = match Identifier::parse(vanilla_name) { Ok(identifier) => identifier, Err(_) => continue };
            let Some(definitions) = definitions.as_array() else { continue };
            for definition in definitions {
                if let Ok(result) = read_definition(definition, vanilla.clone(), None) {
                    for definition in result { consumer(vanilla.clone(), definition); }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v2_reader_emits_real_component_definition() {
        let mappings = serde_json::json!({"minecraft:stick":[{"name":"example:wand","model":"example:wand","components":{"minecraft:max_stack_size":1}}]}).as_object().unwrap().clone();
        let mut values = Vec::new();
        ItemMappingsReaderV2.read(Path::new("custom.json"), &mappings, &mut |identifier, definition| values.push((identifier, definition)));
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].0.to_string(), "minecraft:stick");
        assert_eq!(values[0].1.bedrock_identifier().to_string(), "example:wand");
    }
}
