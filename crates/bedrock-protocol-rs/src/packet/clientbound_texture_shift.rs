//! Textures that change step by step
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundTextureShiftPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundTextureShiftPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum TextureShiftAction {
        Invalid = 0,
        Initialize = 1,
        Start = 2,
        SetEnabled = 3,
        Sync = 4,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 336, internal = true)]
pub struct ClientboundTextureShiftPacket {
    #[wire(U8)]
    pub action: TextureShiftAction,
    pub collection_name: String,
    pub from_step: String,
    pub to_step: String,
    pub all_steps: Vec<String>,
    #[wire(VarUlong)]
    pub current_length_ticks: u64,
    #[wire(VarUlong)]
    pub total_length_ticks: u64,
    pub enabled: bool,
}
