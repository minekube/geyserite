//! The tab and the filter of the recipe book of a furnace
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPlayerFurnaceOptionsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetPlayerFurnaceOptionsPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum FurnaceType {
        None = 0,
        Furnace = 1,
        BlastFurnace = 2,
        Smoker = 3,
    }
}

wire_enum! {
    pub enum FurnaceLeftTabIndex {
        None = 0,
        RecipeFood = 1,
        RecipeItems = 2,
        RecipeBlocks = 3,
        RecipeSearch = 4,
        Inventory = 5,
    }
}

wire_enum! {
    pub enum FurnaceLayout {
        None = 0,
        InventoryOnly = 1,
        Default = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 351, internal = true)]
pub struct SetPlayerFurnaceOptionsPacket {
    #[wire(U8)]
    pub furnace_type: FurnaceType,
    #[wire(VarInt)]
    pub left_tab_index: FurnaceLeftTabIndex,
    pub filtering: bool,
    #[wire(VarInt)]
    pub layout: FurnaceLayout,
}
