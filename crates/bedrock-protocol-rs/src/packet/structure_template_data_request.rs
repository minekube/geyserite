//! The client asks a structure block for its structure
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataRequestPacket.java

use crate::types::{StructureSettings, StructureTemplateRequestOperation};
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 132, internal = true)]
pub struct StructureTemplateDataRequestPacket {
    #[wire(MaxString<256>)]
    pub name: String,
    #[wire(BlockPos)]
    pub position: Vector3i,
    pub settings: StructureSettings,
    #[wire(U8)]
    pub operation: StructureTemplateRequestOperation,
}
