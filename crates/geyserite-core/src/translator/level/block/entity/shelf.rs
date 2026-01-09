//! Chiseled bookshelf (shelf) block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/ShelfBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/ShelfBlockEntityTranslator.java
//!
//! Translates chiseled bookshelf block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for chiseled bookshelf block entities
pub struct ShelfBlockEntityTranslator;

impl BlockEntityTranslator for ShelfBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        let java_nbt = match java_nbt {
            Some(nbt) => nbt,
            None => return,
        };

        if let nbtx::Value::Compound(compound) = java_nbt {
            if let Some(nbtx::Value::List(items)) = compound.get("Items") {
                // Sort items by slot and convert to Bedrock format
                let mut sorted_items: Vec<_> = items.iter()
                    .filter_map(|item| {
                        if let nbtx::Value::Compound(item_compound) = item {
                            let slot = item_compound.get("Slot").and_then(|v| {
                                match v {
                                    nbtx::Value::Byte(b) => Some(*b as i32),
                                    nbtx::Value::Int(i) => Some(*i),
                                    _ => None,
                                }
                            })?;
                            Some((slot, item_compound))
                        } else {
                            None
                        }
                    })
                    .collect();

                sorted_items.sort_by_key(|(slot, _)| *slot);

                // Convert to Bedrock item format
                let bedrock_items: Vec<NbtValue> = sorted_items.iter()
                    .map(|(_, item_compound)| convert_item_to_bedrock(item_compound))
                    .collect();

                if !bedrock_items.is_empty() {
                    builder.put_list("Items", bedrock_items);
                }
            }
        }
    }
}

/// Convert a Java item compound to Bedrock format
fn convert_item_to_bedrock(item: &std::collections::HashMap<String, nbtx::Value>) -> NbtValue {
    let mut bedrock_item = Vec::new();

    // Get item ID
    if let Some(nbtx::Value::String(id)) = item.get("id") {
        bedrock_item.push(("Name".to_string(), NbtValue::String(id.clone())));
    }

    // Get count
    let count = item.get("count").or_else(|| item.get("Count")).and_then(|v| {
        match v {
            nbtx::Value::Byte(b) => Some(*b),
            nbtx::Value::Int(i) => Some(*i as i8),
            _ => None,
        }
    }).unwrap_or(1);
    bedrock_item.push(("Count".to_string(), NbtValue::Byte(count)));

    // Damage value (default 0)
    bedrock_item.push(("Damage".to_string(), NbtValue::Short(0)));

    NbtValue::Compound(bedrock_item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    fn create_item(id: &str, count: i8, slot: i8) -> nbtx::Value {
        let mut item = HashMap::new();
        item.insert("id".to_string(), nbtx::Value::String(id.to_string()));
        item.insert("count".to_string(), nbtx::Value::Byte(count));
        item.insert("Slot".to_string(), nbtx::Value::Byte(slot));
        nbtx::Value::Compound(item)
    }

    #[test]
    fn test_translate_shelf() {
        let translator = ShelfBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::ChiseledBookshelf, 0, 64, 0);

        let items = vec![
            create_item("minecraft:book", 1, 0),
            create_item("minecraft:written_book", 1, 2),
            create_item("minecraft:enchanted_book", 1, 5),
        ];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "Items"));
    }
}
