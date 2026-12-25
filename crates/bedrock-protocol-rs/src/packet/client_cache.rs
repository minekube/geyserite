//! Whether the client keeps chunks, and the ones it does not have
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCacheStatusPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientCacheStatusPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCacheMissResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientCacheMissResponsePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 129, internal = true)]
pub struct ClientCacheStatusPacket {
    pub supported: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ClientCacheBlob {
    pub id: i64,
    #[wire(ByteArray)]
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 136, internal = true)]
pub struct ClientCacheMissResponsePacket {
    #[wire(List<Own, { usize::MAX }>)]
    pub blobs: Vec<ClientCacheBlob>,
}
