//! Ported from: org/geysermc/geyser/translator/level/block/entity/EndGatewayBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct EndGatewayBlockEntityTranslator;

impl BlockEntityTranslator for EndGatewayBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        bedrock.insert("Age".into(), Value::Int(java.int("Age")));
        // Java sometimes does not provide this tag, but Bedrock crashes if it doesn't exist
        let exit = java.compound("ExitPortal");
        // Yes, the axis letters are capitalized
        let exit = ["X", "Y", "Z"].map(|axis| Value::Int(exit.map_or(0, |exit| exit.int(axis))));
        bedrock.insert("ExitPortal".into(), Value::List(exit.into()));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn there_is_always_an_exit() {
        let ints = |values: [i32; 3]| Value::List(values.map(Value::Int).into());
        let tag = translate("end_gateway", &[], Some(map([("Age", Value::Long(7))]))).await;
        assert_eq!(tag, map([("Age", Value::Int(7)), ("ExitPortal", ints([0, 0, 0]))]));
        let exit = compound([("X", Value::Int(1)), ("Y", Value::Int(2)), ("Z", Value::Int(3))]);
        let tag = translate("end_gateway", &[], Some(map([("ExitPortal", exit)]))).await;
        assert_eq!(tag["ExitPortal"], ints([1, 2, 3]));
    }
}
