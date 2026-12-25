//! Opens the Xbox profile of a player
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ShowProfilePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ShowProfilePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 104, internal = true)]
pub struct ShowProfilePacket {
    pub xuid: String,
}
