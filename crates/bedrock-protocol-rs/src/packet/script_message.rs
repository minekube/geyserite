//! A message between the scripts of the client and the server
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ScriptMessagePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ScriptMessagePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 177, internal = true)]
pub struct ScriptMessagePacket {
    pub channel: String,
    pub message: String,
}
