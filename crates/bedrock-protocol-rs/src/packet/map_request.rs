//! The client asks for a map or wants a copy of it
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MapInfoRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MapInfoRequestPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MapCreateLockedCopyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MapCreateLockedCopyPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct MapPixel {
    #[wire(I32Le)]
    pub color: i32,
    pub index: u16,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 68, internal = true)]
pub struct MapInfoRequestPacket {
    #[wire(VarLong)]
    pub unique_map_id: i64,
    /// What the client has drawn itself
    #[wire(LeList<Own, { 128 * 128 }>)]
    pub pixels: Vec<MapPixel>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 131, internal = true)]
pub struct MapCreateLockedCopyPacket {
    #[wire(VarLong)]
    pub original_map_id: i64,
    #[wire(VarLong)]
    pub new_map_id: i64,
}
