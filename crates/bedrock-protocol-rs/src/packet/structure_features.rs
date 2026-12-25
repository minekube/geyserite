//! Jigsaw structures, and the one the player is in
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/JigsawStructureDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/JigsawStructureDataPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CurrentStructureFeaturePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CurrentStructureFeaturePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 313, internal = true)]
pub struct JigsawStructureDataPacket {
    /// In network format
    #[wire(NetworkNbt)]
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 314, internal = true)]
pub struct CurrentStructureFeaturePacket {
    pub feature: String,
}
