//! Ported from: org/geysermc/geyser/translator/level/block/entity/BannerBlockEntityTranslator.java

use nbtx::{FieldType, Value};

use super::BlockEntityTranslator;
use crate::inventory::{convert_banner_patterns_from_nbt, is_ominous_banner_nbt};
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct BannerBlockEntityTranslator;

impl BlockEntityTranslator for BannerBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        state: BlockState,
    ) {
        if let Some(color) = state.block().and_then(crate::level::block::java_block::JavaBlock::dye_color) {
            bedrock.insert("Base".into(), Value::Int(15 - color));
        }
        let Some(java) = java else { return };
        let patterns = java.list("patterns");
        if !patterns.is_empty() {
            if is_ominous_banner_nbt(patterns) {
                // This is an ominous banner. The patterns don't fit, but Bedrock has a type for it
                bedrock.insert("Type".into(), Value::Int(1));
            } else {
                let patterns = convert_banner_patterns_from_nbt(patterns);
                bedrock.insert("Patterns".into(), Value::list(FieldType::Compound, patterns));
            }
        }
        if let Some(name) = java.get("CustomName") {
            bedrock.insert("CustomName".into(), name.clone());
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
    use crate::inventory::banner::OMINOUS_BANNER_PATTERN;

    fn pattern(pattern: &str, color: &str) -> Value {
        compound([("pattern", string(pattern)), ("color", string(color))])
    }

    #[tokio::test]
    async fn the_block_has_the_base_color() {
        assert_eq!(translate("white_banner", &[], None).await, map([("Base", Value::Int(15))]));
        assert_eq!(translate("black_wall_banner", &[], None).await, map([("Base", Value::Int(0))]));
    }

    #[tokio::test]
    async fn patterns_are_converted() {
        let java = map([("patterns", Value::List(vec![pattern("minecraft:creeper", "red")]))]);
        let tag = translate("red_banner", &[], Some(java)).await;
        let expected = compound([("Pattern", string("cre")), ("Color", Value::Int(1))]);
        assert_eq!(tag["Patterns"], Value::List(vec![expected]));
        assert_eq!(tag["Base"], Value::Int(1));
    }

    #[tokio::test]
    async fn patterns_without_a_namespace_and_unknown_ones_are_layers() {
        let patterns = vec![pattern("creeper", "red"), pattern("my_pack:logo", "white")];
        let java = map([("patterns", Value::List(patterns))]);
        let tag = translate("red_banner", &[], Some(java)).await;
        let layer = |id, color| compound([("Pattern", string(id)), ("Color", Value::Int(color))]);
        assert_eq!(tag["Patterns"], Value::List(vec![layer("cre", 1), layer("b", 15)]));
    }

    #[tokio::test]
    async fn an_ominous_banner_is_a_type() {
        let patterns = OMINOUS_BANNER_PATTERN.iter().map(|(id, color)| {
            pattern(id.java_identifier(), color.java_identifier())
        });
        let java = map([("patterns", Value::List(patterns.collect()))]);
        let tag = translate("white_banner", &[], Some(java)).await;
        assert_eq!(tag, map([("Base", Value::Int(15)), ("Type", Value::Int(1))]));
    }
}
