//! The player looks through a camera entity of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 73, internal = true)]
pub struct CameraPacket {
    #[wire(VarLong)]
    pub camera_unique_entity_id: i64,
    #[wire(VarLong)]
    pub player_unique_entity_id: i64,
}
