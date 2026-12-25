//! Ported from: org/geysermc/geyser/translator/level/block/entity/ShelfBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::item::parser::java_item_stack_to_bedrock;
use crate::session::GeyserSession;
use crate::translator::item::item_details::item_nbt;
use crate::util::nbt_map::{Compound, NbtMapExt};

const SLOT_COUNT: usize = 3;

pub struct ShelfBlockEntityTranslator;

impl BlockEntityTranslator for ShelfBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        // Bedrock determines the position of an item by its list index, so the empty slots need an
        // item, too
        let mut items = vec![item_nbt("", 0, 0); SLOT_COUNT];
        for stack in java.compounds("Items") {
            if let Some(item) = items.get_mut(stack.byte("Slot") as usize) {
                *item = java_item_stack_to_bedrock(session, stack);
            }
        }
        let items = items.into_iter().map(Value::Compound).collect();
        bedrock.insert("Items".into(), Value::List(items));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn empty_slots_are_there() {
        let tag = translate("oak_shelf", &[], Some(map([]))).await;
        let empty = compound([
            ("Name", string("")),
            ("Count", Value::Byte(0)),
            ("Damage", Value::Short(0)),
        ]);
        assert_eq!(tag, map([("Items", Value::List(vec![empty; 3]))]));
    }

    #[tokio::test]
    async fn items_are_where_they_were() {
        let sword = compound([
            ("Slot", Value::Byte(1)),
            ("id", string("minecraft:diamond_sword")),
            ("count", Value::Int(1)),
        ]);
        let java = map([("Items", Value::List(vec![sword]))]);
        let tag = translate("oak_shelf", &[], Some(java)).await;
        let names: Vec<_> = tag.compounds("Items").map(|item| item.string("Name")).collect();
        assert_eq!(names, ["", "minecraft:diamond_sword", ""]);
    }

    #[tokio::test]
    async fn potions_keep_their_kind() {
        let healing = compound([("potion", string("minecraft:healing"))]);
        let potion = compound([
            ("Slot", Value::Byte(0)),
            ("id", string("minecraft:potion")),
            ("count", Value::Int(1)),
            ("components", compound([("minecraft:potion_contents", healing)])),
        ]);
        let java = map([("Items", Value::List(vec![potion]))]);
        let tag = translate("oak_shelf", &[], Some(java)).await;
        let healing = i32::from(crate::inventory::Potion::Healing.bedrock_id());
        assert_eq!(tag.compounds("Items").next().unwrap().int("Damage"), healing);
    }
}
