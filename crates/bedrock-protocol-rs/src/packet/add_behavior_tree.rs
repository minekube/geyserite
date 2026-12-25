//! The behavior of an entity, as JSON
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddBehaviorTreePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddBehaviorTreePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 89, internal = true)]
pub struct AddBehaviorTreePacket {
    pub behavior_tree_json: String,
}
