//! The packets that tell the client about the server it is on
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerStoreInfoPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerPresenceInfoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet

use crate::types::{ClientStoreEntrypointConfiguration, PresenceConfiguration};
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 346, internal = true)]
pub struct ServerStoreInfoPacket {
    pub store: Option<ClientStoreEntrypointConfiguration>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 347, internal = true)]
pub struct ServerPresenceInfoPacket {
    pub presence_configuration: Option<PresenceConfiguration>,
}
