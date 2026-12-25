//! Ported from: org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::Compound;

pub struct SkullBlockEntityTranslator;

impl BlockEntityTranslator for SkullBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        _: Option<&Compound>,
        state: BlockState,
    ) {
        // Could be a wall skull block otherwise, which has rotation in its Bedrock state
        if let Some(rotation) = state.number("rotation") {
            bedrock.insert("Rotation".into(), Value::Float(rotation as f32 * 22.5));
        }
        if state.is_true("powered") {
            bedrock.insert("MouthMoving".into(), Value::Byte(1));
        }
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn a_skull_on_the_ground_is_rotated() {
        let tag = translate("creeper_head", &[("rotation", "3"), ("powered", "false")], None).await;
        assert_eq!(tag, map([("Rotation", Value::Float(67.5))]));
    }

    #[tokio::test]
    async fn a_powered_skull_moves_its_mouth() {
        let tag = translate("dragon_wall_head", &[("powered", "true")], None).await;
        assert_eq!(tag, map([("MouthMoving", Value::Byte(1))]));
    }
}
