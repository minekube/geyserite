//! Changes a property of an entity
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ChangeMobPropertyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ChangeMobPropertyPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 182, internal = true)]
pub struct ChangeMobPropertyPacket {
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    pub property: String,
    pub bool_value: bool,
    pub string_value: String,
    pub int_value: i32,
    pub float_value: f32,
}
