//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventoryContentPacket.java

use crate::wire::prelude::*;
use crate::types::{FullContainerName, ItemData};

/// All the items of a container
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 49, internal = true)]
pub struct InventoryContentPacket {
    #[wire(VarUint)]
    pub container_id: u32,
    #[wire(List<StackSince<1001>>)]
    pub contents: Vec<ItemData>,
    pub container_name_data: FullContainerName,
    /// The bundle, if these are the items inside of one
    #[wire(StackSince<1001>)]
    pub storage_item: ItemData,
}

impl InventoryContentPacket {
    pub fn with_contents(container_id: u32, contents: Vec<ItemData>) -> Self {
        Self { container_id, contents, ..Self::default() }
    }
}
