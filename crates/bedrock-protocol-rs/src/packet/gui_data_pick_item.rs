//! Shows the name of a picked item above the hotbar
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GuiDataPickItemPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GuiDataPickItemPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 54, internal = true)]
pub struct GuiDataPickItemPacket {
    pub description: String,
    pub item_effects: String,
    #[wire(I32Le)]
    pub hotbar_slot: i32,
}
