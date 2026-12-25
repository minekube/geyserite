//! A block changes together with an entity, like falling sand
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateBlockSyncedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateBlockSyncedPacket.java

use super::UpdateBlockPacket;
use crate::wire::prelude::*;

wire_enum! {
    pub enum BlockSyncType {
        None = 0,
        Create = 1,
        Destroy = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 110, internal = true)]
pub struct UpdateBlockSyncedPacket {
    #[wire(Packet)]
    pub update: UpdateBlockPacket,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(VarUlong)]
    pub sync_type: BlockSyncType,
}
