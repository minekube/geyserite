//! Ported from: org/geysermc/geyser/translator/level/block/entity/BrushableBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

/// Suspicious sand and gravel
pub struct BrushableBlockEntityTranslator;

impl BlockEntityTranslator for BrushableBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        state: BlockState,
    ) {
        let Some(java) = java else { return };
        let Some(item) = java.compound("item").filter(|item| !item.is_empty()) else { return };
        // The Java server sends no direction when the item recedes back into the block (if the
        // player stops brushing)
        let Some(direction) = java.long_or_none("hit_direction").filter(|it| *it != -1) else {
            return;
        };
        let id = item.string("id");
        if id == "minecraft:air" {
            return; // The server sends air when the block contains nothing
        }
        let Some(mapping) = session.item_mappings().get_by_identifier(id) else { return };
        let item = Compound::from([
            ("Name".into(), Value::String(mapping.bedrock_identifier.clone())),
            ("Count".into(), Value::Byte(item.byte("count"))),
        ]);
        bedrock.insert("item".into(), Value::Compound(item));
        // Controls which side the item protrudes from
        bedrock.insert("brush_direction".into(), Value::Byte(direction as i8));
        // Controls how much the item protrudes
        let dusted = state.number("dusted").unwrap_or_default();
        bedrock.insert("brush_count".into(), Value::Int(dusted));
        // The type of brushable block, not sure why Bedrock requires this
        let identifier = session.get_bedrock_block(state.java_id()).identifier.clone();
        let identifier = identifier.strip_prefix("minecraft:").unwrap_or(&identifier);
        bedrock.insert("type".into(), Value::String(identifier.into()));
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}
