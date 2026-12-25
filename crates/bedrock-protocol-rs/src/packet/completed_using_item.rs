//! The player has eaten, thrown or used an item
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CompletedUsingItemPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CompletedUsingItemPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum ItemUseType {
        Unknown = -1,
        EquipArmor = 0,
        Eat = 1,
        Attack = 2,
        Consume = 3,
        Throw = 4,
        Shoot = 5,
        Place = 6,
        FillBottle = 7,
        FillBucket = 8,
        PourBucket = 9,
        UseTool = 10,
        Interact = 11,
        Retrieved = 12,
        Dyed = 13,
        Traded = 14,
        BrushingCompleted = 15,
        OpenedVault = 16,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 142, internal = true)]
pub struct CompletedUsingItemPacket {
    pub item_id: u16,
    #[wire(I32Le)]
    pub use_type: ItemUseType,
}
