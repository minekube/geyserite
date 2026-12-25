//! Ported from: org/geysermc/geyser/translator/level/block/entity/CommandBlockBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::text::convert_lenient_nbt_message;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct CommandBlockBlockEntityTranslator;

impl BlockEntityTranslator for CommandBlockBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        state: BlockState,
    ) {
        // Otherwise the values aren't there
        let Some(java) = java.filter(|java| java.len() >= 5) else { return };
        // Java infers from the block state, but Bedrock needs it in the tag
        let conditional = Value::Byte(state.is_true("conditional").into());
        bedrock.insert("conditionalMode".into(), conditional);
        // Java and Bedrock values
        for key in ["conditionMet", "auto", "powered", "TrackOutput", "UpdateLastExecution"] {
            bedrock.insert(key.into(), Value::Byte(java.byte(key)));
        }
        let name = convert_lenient_nbt_message(java.get("CustomName"), &session.locale());
        bedrock.insert("CustomName".into(), Value::String(name));
        bedrock.insert("Command".into(), Value::String(java.string("Command").into()));
        bedrock.insert("SuccessCount".into(), Value::Int(java.int("SuccessCount")));
        bedrock.insert("LastExecution".into(), Value::Long(java.long("LastExecution")));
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
    async fn the_block_knows_whether_it_is_conditional() {
        let java = map([
            ("Command", string("say hi")),
            ("SuccessCount", Value::Int(3)),
            ("auto", Value::Byte(1)),
            ("powered", Value::Byte(0)),
            ("CustomName", string("Bob")),
        ]);
        let conditional = [("conditional", "true")];
        let tag = translate("command_block", &conditional, Some(java)).await;
        let expected = map([
            ("conditionalMode", Value::Byte(1)),
            ("conditionMet", Value::Byte(0)),
            ("auto", Value::Byte(1)),
            ("powered", Value::Byte(0)),
            ("TrackOutput", Value::Byte(0)),
            ("UpdateLastExecution", Value::Byte(0)),
            ("CustomName", string("§rBob")),
            ("Command", string("say hi")),
            ("SuccessCount", Value::Int(3)),
            ("LastExecution", Value::Long(0)),
        ]);
        assert_eq!(tag, expected);
        let little = map([("Command", string("say hi"))]);
        assert_eq!(translate("command_block", &conditional, Some(little)).await, map([]));
    }
}
