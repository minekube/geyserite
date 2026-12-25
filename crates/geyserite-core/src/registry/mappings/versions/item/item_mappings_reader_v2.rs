//! Custom items in the second format of mappings files
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/item/ItemMappingsReader_v2.java

use std::path::Path;
use std::sync::Arc;

use geyserite_api::{CustomItemDefinition, Identifier};
use serde_json::{Map, Value};

use crate::registry::mappings::item_definition_reader::read_definition;
use crate::registry::mappings::util::node_reader::Node;
use crate::registry::mappings::MappingsReader;

pub struct ItemMappingsReaderV2;

impl MappingsReader<Identifier, Arc<dyn CustomItemDefinition>> for ItemMappingsReaderV2 {
    fn read(
        &self,
        file: &Path,
        mappings: &Map<String, Value>,
        consumer: &mut dyn FnMut(Identifier, Arc<dyn CustomItemDefinition>),
    ) {
        for (key, definitions) in mappings {
            let Some(definitions) = definitions.as_array() else {
                tracing::error!("Item definitions key {key} was not an array!");
                continue;
            };
            let log = |error: &dyn std::fmt::Display| {
                tracing::error!(
                    "Error reading definition(s) for vanilla Java item {key} in custom mappings \
                     file: {}: {error}",
                    file.display()
                );
            };
            let vanilla_item = match Identifier::parse(key) {
                Ok(vanilla_item) => vanilla_item,
                Err(error) => {
                    log(&error);
                    continue;
                }
            };
            let context = format!("item definition(s) for vanilla Java item {vanilla_item}");
            for definition in definitions {
                let node = Node::new(definition, context.clone());
                let mut consumer = |definition| consumer(vanilla_item.clone(), definition);
                if let Err(error) = read_definition(&node, &vanilla_item, None, &mut consumer) {
                    log(&error);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_invalid_definition_does_not_stop_the_others() {
        let mappings = json!({
            "stick": [
                { "type": "unknown" },
                "wand",
                { "bedrock_identifier": "wand", "model": "my_pack:wand" }
            ],
            "minecraft:bow": { "bedrock_identifier": "bow", "model": "bow" },
            "Not An Item": [{ "bedrock_identifier": "other", "model": "other" }]
        });
        let mut read = Vec::new();
        let file = Path::new("custom.json");
        ItemMappingsReaderV2.read(file, mappings.as_object().unwrap(), &mut |item, definition| {
            read.push((item.to_string(), definition.bedrock_identifier().to_string()));
        });
        let wand = ("minecraft:stick".to_string(), "geyser_custom:wand".to_string());
        assert_eq!(read, [wand]);
    }
}
