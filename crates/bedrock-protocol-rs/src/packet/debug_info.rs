//! Text for the debug screen of an entity
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DebugInfoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DebugInfoPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 155, internal = true)]
pub struct DebugInfoPacket {
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    pub data: String,
}
