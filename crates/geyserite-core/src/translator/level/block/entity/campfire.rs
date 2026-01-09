//! Campfire block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/CampfireBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/CampfireBlockEntityTranslator.java
//!
//! Translates campfire block entity data from Java to Bedrock format.
//! Campfires can hold up to 4 items being cooked.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for campfire block entities
///
/// Campfires can have up to 4 items being cooked simultaneously.
/// Java stores items in an "Items" list with slot indices 0-3.
/// Bedrock uses separate fields "Item1" through "Item4".
pub struct CampfireBlockEntityTranslator;

impl CampfireBlockEntityTranslator {
    /// Convert a Java item NBT tag to a Bedrock item NBT compound
    ///
    /// Java campfire items have:
    /// - id: String (e.g., "minecraft:beef")
    /// - count: Byte (usually 1)
    /// - Slot: Byte (0-3)
    ///
    /// Bedrock item format:
    /// - Name: String (Bedrock item ID, e.g., "minecraft:beef")
    /// - Count: Byte
    /// - Damage: Short (data value, 0 for most items)
    fn convert_item(item_compound: &std::collections::HashMap<String, nbtx::Value>) -> Vec<(String, NbtValue)> {
        let mut result = Vec::new();

        // Get the item ID
        let item_id = item_compound.get("id").and_then(|v| {
            if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
        });

        // Get the count
        let count = item_compound.get("count").and_then(|v| {
            match v {
                nbtx::Value::Byte(b) => Some(*b),
                nbtx::Value::Int(i) => Some(*i as i8),
                _ => None,
            }
        }).unwrap_or(1);

        if let Some(id) = item_id {
            // Convert Java identifier to Bedrock
            // For most food items, the identifiers are the same
            // Some items need mapping (handled by item registry in full implementation)
            let bedrock_id = convert_java_item_id_to_bedrock(id);

            result.push(("Name".to_string(), NbtValue::String(bedrock_id)));
            result.push(("Count".to_string(), NbtValue::Byte(count)));
            result.push(("Damage".to_string(), NbtValue::Short(0)));
        }

        result
    }
}

/// Convert a Java item identifier to Bedrock format
///
/// Most food items have the same identifier on both platforms.
/// This function handles the conversion, defaulting to the same ID if no mapping exists.
fn convert_java_item_id_to_bedrock(java_id: &str) -> String {
    // Most campfire-cookable items have the same ID
    // Items that can be cooked on campfires are typically foods like:
    // - Raw/cooked meats (beef, porkchop, chicken, mutton, rabbit, cod, salmon)
    // - Kelp
    // - Potato
    //
    // These all have the same identifier on Java and Bedrock
    java_id.to_string()
}

impl BlockEntityTranslator for CampfireBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // If no Java NBT, nothing to translate
        let java_nbt = match java_nbt {
            Some(nbt) => nbt,
            None => return,
        };

        if let nbtx::Value::Compound(compound) = java_nbt {
            // Get the Items list
            if let Some(nbtx::Value::List(items)) = compound.get("Items") {
                for item_nbt in items {
                    if let nbtx::Value::Compound(item_compound) = item_nbt {
                        // Get the slot index
                        let slot = item_compound.get("Slot").and_then(|v| {
                            match v {
                                nbtx::Value::Byte(b) => Some(*b as i32),
                                nbtx::Value::Int(i) => Some(*i),
                                _ => None,
                            }
                        });

                        if let Some(slot) = slot {
                            // Java slots are 0-indexed, Bedrock uses "Item1" through "Item4"
                            let bedrock_slot = slot + 1;
                            let field_name = format!("Item{}", bedrock_slot);

                            let bedrock_item = Self::convert_item(item_compound);
                            if !bedrock_item.is_empty() {
                                builder.put_compound(&field_name, bedrock_item);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    fn create_test_builder() -> BlockEntityNbtBuilder {
        BlockEntityNbtBuilder::new(BlockEntityType::Campfire, 0, 64, 0)
    }

    fn create_item_nbt(id: &str, count: i8, slot: i8) -> nbtx::Value {
        let mut item = HashMap::new();
        item.insert("id".to_string(), nbtx::Value::String(id.to_string()));
        item.insert("count".to_string(), nbtx::Value::Byte(count));
        item.insert("Slot".to_string(), nbtx::Value::Byte(slot));
        nbtx::Value::Compound(item)
    }

    #[test]
    fn test_translate_empty_nbt() {
        let translator = CampfireBlockEntityTranslator;
        let mut builder = create_test_builder();

        translator.translate_tag(None, 0, &mut builder);

        // Should have no item fields
        assert!(builder.fields.is_empty());
    }

    #[test]
    fn test_translate_no_items() {
        let translator = CampfireBlockEntityTranslator;
        let mut builder = create_test_builder();

        let compound = HashMap::new();
        let java_nbt = nbtx::Value::Compound(compound);

        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have no item fields
        assert!(builder.fields.is_empty());
    }

    #[test]
    fn test_translate_single_item() {
        let translator = CampfireBlockEntityTranslator;
        let mut builder = create_test_builder();

        let items = vec![create_item_nbt("minecraft:beef", 1, 0)];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have Item1 field
        let has_item1 = builder.fields.iter().any(|(k, _)| k == "Item1");
        assert!(has_item1, "Should have Item1 field");
    }

    #[test]
    fn test_translate_multiple_items() {
        let translator = CampfireBlockEntityTranslator;
        let mut builder = create_test_builder();

        let items = vec![
            create_item_nbt("minecraft:beef", 1, 0),
            create_item_nbt("minecraft:porkchop", 1, 2),
            create_item_nbt("minecraft:salmon", 1, 3),
        ];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have Item1, Item3, Item4 fields (slot 0, 2, 3 -> bedrock 1, 3, 4)
        let has_item1 = builder.fields.iter().any(|(k, _)| k == "Item1");
        let has_item3 = builder.fields.iter().any(|(k, _)| k == "Item3");
        let has_item4 = builder.fields.iter().any(|(k, _)| k == "Item4");

        assert!(has_item1, "Should have Item1 field");
        assert!(has_item3, "Should have Item3 field");
        assert!(has_item4, "Should have Item4 field");
    }

    #[test]
    fn test_item_conversion() {
        let mut item_compound = HashMap::new();
        item_compound.insert("id".to_string(), nbtx::Value::String("minecraft:chicken".to_string()));
        item_compound.insert("count".to_string(), nbtx::Value::Byte(1));

        let result = CampfireBlockEntityTranslator::convert_item(&item_compound);

        // Should have Name, Count, Damage
        assert_eq!(result.len(), 3);

        let name = result.iter().find(|(k, _)| k == "Name");
        let count = result.iter().find(|(k, _)| k == "Count");
        let damage = result.iter().find(|(k, _)| k == "Damage");

        assert!(matches!(name, Some((_, NbtValue::String(s))) if s == "minecraft:chicken"));
        assert!(matches!(count, Some((_, NbtValue::Byte(1)))));
        assert!(matches!(damage, Some((_, NbtValue::Short(0)))));
    }
}
