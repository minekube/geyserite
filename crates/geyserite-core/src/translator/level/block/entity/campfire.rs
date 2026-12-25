//! Ported from: org/geysermc/geyser/translator/level/block/entity/CampfireBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::item::item_details::item_nbt;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct CampfireBlockEntityTranslator;

impl BlockEntityTranslator for CampfireBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        for item in java.compounds("Items") {
            let mapping = session.item_mappings().get_by_identifier(item.string("id"));
            let (identifier, data) = mapping.map_or(("minecraft:air", 0), |mapping| {
                (&mapping.bedrock_identifier, mapping.bedrock_data)
            });
            let slot = i32::from(item.byte("Slot")) + 1;
            let item = item_nbt(identifier, item.int("count"), data as i16);
            bedrock.insert(format!("Item{slot}"), Value::Compound(item));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn every_item_has_its_slot() {
        let item = |id| {
            compound([("id", string(id)), ("count", Value::Int(1)), ("Slot", Value::Byte(2))])
        };
        // Without a mapping the item can't be shown
        let java = map([("Items", Value::List(vec![item("minecraft:unknown")]))]);
        let expected = compound([
            ("Name", string("minecraft:air")),
            ("Count", Value::Byte(1)),
            ("Damage", Value::Short(0)),
        ]);
        assert_eq!(translate("campfire", &[], Some(java)).await, map([("Item3", expected)]));
    }
}
