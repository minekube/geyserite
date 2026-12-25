//! An entity hits the ground
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EntityFallPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EntityFallPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 37, internal = true)]
pub struct EntityFallPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub fall_distance: f32,
    pub in_void: bool,
}
