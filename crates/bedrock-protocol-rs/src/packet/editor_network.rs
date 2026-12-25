//! A message of the editor
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EditorNetworkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EditorNetworkPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 190, internal = true)]
pub struct EditorNetworkPacket {
    pub route_to_manager: bool,
    /// Any tag, in network format
    #[wire(NetworkTag)]
    pub payload: Vec<u8>,
}
