//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddItemEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddItemEntityPacket.java

use crate::types::{EntityDataMap, ItemData};
use crate::wire::prelude::*;

/// Spawns a dropped item
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 15, internal = true)]
pub struct AddItemEntityPacket {
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub item_in_hand: ItemData,
    pub position: (f32, f32, f32),
    pub motion: (f32, f32, f32),
    pub metadata: EntityDataMap,
    pub from_fishing: bool,
}
