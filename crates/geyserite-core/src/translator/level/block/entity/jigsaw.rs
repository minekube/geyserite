//! Ported from: org/geysermc/geyser/translator/level/block/entity/JigsawBlockBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct JigsawBlockBlockEntityTranslator;

impl BlockEntityTranslator for JigsawBlockBlockEntityTranslator {
    fn translate_tag(&self, _: &GeyserSession, bedrock: &mut Compound, java: Option<&Compound>, state: BlockState) {
        let Some(java) = java else { return };
        let joint = java.string_or_none("joint").unwrap_or_else(|| {
            // Tag is not present in at least 1.14.4 Paper. The name of an orientation starts with
            // the direction of the front.
            let orientation = state.value("orientation").unwrap_or_default();
            let vertical = orientation.starts_with("up") || orientation.starts_with("down");
            if vertical {
                "rollable"
            } else {
                "aligned"
            }
        });
        bedrock.insert("joint".into(), Value::String(joint.into()));
        for key in ["name", "final_state", "target"] {
            bedrock.insert(key.into(), Value::String(java.string(key).into()));
        }
        // Java Geyser reads `target_pool` here, which no server sends. So the client doesn't know the
        // pool, and it is gone when somebody saves the block.
        bedrock.insert("target_pool".into(), Value::String(java.string("pool").into()));
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;

    #[tokio::test]
    async fn the_joint_may_follow_from_the_orientation() {
        for (orientation, joint) in [("up_north", "rollable"), ("west_up", "aligned")] {
            let java = map([("name", string("a:b")), ("pool", string("a:c"))]);
            let tag = translate("jigsaw", &[("orientation", orientation)], Some(java)).await;
            assert_eq!(tag["joint"], string(joint));
            assert_eq!(tag["name"], string("a:b"));
            assert_eq!(tag["target_pool"], string("a:c"));
            assert_eq!(tag["target"], string(""));
        }
        let java = map([("joint", string("rollable"))]);
        let tag = translate("jigsaw", &[("orientation", "west_up")], Some(java)).await;
        assert_eq!(tag["joint"], string("rollable"));
    }
}
