//! Another player joins on the same device
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SubClientLoginPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SubClientLoginPacket.java

use super::login::AuthPayload;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 94, internal = true)]
pub struct SubClientLoginPacket {
    #[wire(super::login::Jwts)]
    pub jwts: (AuthPayload, String),
}
