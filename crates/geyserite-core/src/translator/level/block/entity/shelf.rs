//! Shelf block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/ShelfBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/ShelfBlockEntityTranslator.java
//!
//! Translates shelf block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Number of item slots a shelf has.
///
/// Ported from: `ShelfBlockEntityTranslator.SLOT_COUNT` (upstream commit
/// 2f1cb9b708d8dff0448aea97198d42de191297ca, "Fix: Shelf block entity items rendered in wrong
/// slot for Bedrock clients (#6225)").
const SLOT_COUNT: usize = 3;

/// Translator for shelf block entities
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
                // Ported from: upstream commit 2f1cb9b708d8dff0448aea97198d42de191297ca. Bedrock
                // determines shelf item position by list index rather than a Slot tag, so a
                // sparse Items list (skipping unoccupied slots, as the old sort-and-collect
                // approach did) causes items to shift left into the wrong visual position. We
                // must produce a dense SLOT_COUNT-element list with an empty item placeholder
                // for unoccupied slots. Verified with BDS 1.26.0.2 (per upstream).
                let mut slots: Vec<NbtValue> = (0..SLOT_COUNT).map(|_| empty_item()).collect();

                for item in items {
                    if let nbtx::Value::Compound(item_compound) = item {
                        let slot = item_compound.get("Slot").and_then(|v| match v {
                            nbtx::Value::Byte(b) => Some(*b as i32),
                            nbtx::Value::Int(i) => Some(*i),
                            _ => None,
                        });
                        if let Some(slot) = slot {
                            if slot >= 0 && (slot as usize) < SLOT_COUNT {
                                slots[slot as usize] = convert_item_to_bedrock(item_compound);
                            }
                        }
                    }
                }

                builder.put_list("Items", slots);
            }
        }
    }
}

/// The Bedrock NBT representation of an empty item slot: an item with an empty name, 0 count,
/// and 0 damage.
///
/// Ported from: `BedrockItemBuilder.EMPTY_ITEM` (`BedrockItemBuilder.createItemNbt("", 0, 0)`,
/// same upstream commit as above).
fn empty_item() -> NbtValue {
    NbtValue::Compound(vec![
        ("Name".to_string(), NbtValue::String(String::new())),
        ("Count".to_string(), NbtValue::Byte(0)),
        ("Damage".to_string(), NbtValue::Short(0)),
    ])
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
        ];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "Items"));
    }

    /// Regression test for upstream commit 2f1cb9b708d8dff0448aea97198d42de191297ca ("Fix: Shelf
    /// block entity items rendered in wrong slot for Bedrock clients (#6225)"): Bedrock
    /// determines item position by list index, so a sparse Java `Items` list (e.g. only slots 0
    /// and 2 occupied) must translate to a dense `SLOT_COUNT`-length Bedrock list with an empty
    /// item placeholder at the unoccupied slot 1 - not a 2-element list that shifts the slot-2
    /// item left into visual position 1.
    #[test]
    fn test_translate_shelf_produces_dense_list_with_correct_positions() {
        let translator = ShelfBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::ChiseledBookshelf, 0, 64, 0);

        // Slot 1 intentionally left unoccupied.
        let items = vec![
            create_item("minecraft:book", 1, 0),
            create_item("minecraft:enchanted_book", 1, 2),
        ];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        let (_, items_value) = builder
            .fields
            .iter()
            .find(|(k, _)| k == "Items")
            .expect("Items field must be present");
        let NbtValue::List(slots) = items_value else {
            panic!("Items field must be a list");
        };

        // Always exactly SLOT_COUNT entries, regardless of how many slots were occupied.
        assert_eq!(slots.len(), SLOT_COUNT);

        fn item_name(value: &NbtValue) -> &str {
            let NbtValue::Compound(fields) = value else {
                panic!("slot entry must be a compound");
            };
            let Some((_, NbtValue::String(name))) = fields.iter().find(|(k, _)| k == "Name")
            else {
                panic!("slot entry must have a Name field");
            };
            name
        }

        assert_eq!(item_name(&slots[0]), "minecraft:book");
        // The unoccupied middle slot must stay empty, not get filled by the slot-2 item.
        assert_eq!(item_name(&slots[1]), "");
        assert_eq!(item_name(&slots[2]), "minecraft:enchanted_book");
    }

    /// A Java `Slot` index outside `0..SLOT_COUNT` must be dropped rather than panicking or
    /// corrupting another slot - matches Java's `slot >= 0 && slot < SLOT_COUNT` bounds check.
    #[test]
    fn test_translate_shelf_ignores_out_of_bounds_slot() {
        let translator = ShelfBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::ChiseledBookshelf, 0, 64, 0);

        let items = vec![create_item("minecraft:book", 1, 5)];

        let mut compound = HashMap::new();
        compound.insert("Items".to_string(), nbtx::Value::List(items));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        let (_, items_value) = builder
            .fields
            .iter()
            .find(|(k, _)| k == "Items")
            .expect("Items field must be present");
        let NbtValue::List(slots) = items_value else {
            panic!("Items field must be a list");
        };
        assert_eq!(slots.len(), SLOT_COUNT);
    }
}
