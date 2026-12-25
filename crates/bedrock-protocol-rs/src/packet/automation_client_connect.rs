//! Tells the client to connect to a web socket server
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AutomationClientConnectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AutomationClientConnectPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 95, internal = true)]
pub struct AutomationClientConnectPacket {
    pub address: String,
}
