//! Custom items in the second format of mappings files
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/item/ItemMappingsReader_v2.java

use std::fmt::Display;
use std::sync::Arc;

use geyserite_api::{CustomItemDefinition, Identifier};

use crate::registry::mappings::item_definition_reader::read_definition;
use crate::registry::mappings::mappings_reader::{Context, MappingsReader};
use crate::registry::mappings::util::node_reader::Node;

pub struct ItemMappingsReaderV2;

impl MappingsReader<Identifier, Arc<dyn CustomItemDefinition>> for ItemMappingsReaderV2 {
    fn read(&self, context: &mut Context<'_, Identifier, Arc<dyn CustomItemDefinition>>) {
        for (key, definitions) in context.sorted_mappings() {
            let Some(definitions) = definitions.as_array() else {
                context.report_error(format!("item definitions key {key} was not an array!"));
                continue;
            };
            let failed = |error: &dyn Display| {
                format!("failed reading definition(s) for vanilla Java item {key}: {error}")
            };
            let vanilla_item = match Identifier::parse(key) {
                Ok(vanilla_item) => vanilla_item,
                Err(error) => {
                    context.report_error(failed(&error));
                    continue;
                }
            };
            let task = format!("item definition(s) for vanilla Java item {vanilla_item}");
            for definition in definitions {
                let node = Node::new(definition, task.clone());
                let mut consumer = |definition| {
                    if let Err(error) = context.accept(vanilla_item.clone(), definition) {
                        context.report_error(failed(&error));
                    }
                };
                if let Err(error) = read_definition(&node, &vanilla_item, None, &mut consumer) {
                    context.report_error(failed(&error));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::mappings::mappings_reader::read_all;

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
        let (read, errors) = read_all(&ItemMappingsReaderV2, &mappings);
        let read = read.iter().map(|(item, it)| (item.to_string(), it.bedrock_identifier().to_string()));
        let wand = ("minecraft:stick".to_string(), "geyser_custom:wand".to_string());
        assert_eq!(read.collect::<Vec<_>>(), [wand]);
        assert_eq!(errors.len(), 4);
        assert!(errors[0].starts_with("failed reading definition(s) for vanilla Java item Not An Item: "));
        assert_eq!(errors[1], "item definitions key minecraft:bow was not an array!");
    }
}
