//! The player has crafted something
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CraftingEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CraftingEventPacket.java

use crate::types::ItemData;
use crate::wire::prelude::*;

wire_enum! {
    pub enum CraftingType {
        Inventory = 0,
        Crafting = 1,
        Workbench = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 53, internal = true)]
pub struct CraftingEventPacket {
    pub container_id: u8,
    #[wire(VarInt)]
    pub crafting_type: CraftingType,
    pub uuid: uuid::Uuid,
    #[wire(List<Own, 9>)]
    pub inputs: Vec<ItemData>,
    #[wire(List<Own, 2>)]
    pub outputs: Vec<ItemData>,
}
