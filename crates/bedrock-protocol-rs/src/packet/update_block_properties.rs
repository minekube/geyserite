//! The properties of custom blocks
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateBlockPropertiesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateBlockPropertiesPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 134, internal = true)]
pub struct UpdateBlockPropertiesPacket {
    /// In network format
    #[wire(NetworkNbt)]
    pub properties: Vec<u8>,
}
