//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java

use crate::wire::prelude::*;

/// The NBT of a block entity, for example the text of a sign
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 56, internal = true)]
pub struct BlockEntityDataPacket {
    #[wire(BlockPos)]
    pub block_position: Vector3i,
    /// In network format
    #[wire(NetworkNbt)]
    pub data: Vec<u8>,
}

impl BlockEntityDataPacket {
    pub fn with_data(block_position: Vector3i, data: Vec<u8>) -> Self {
        Self { block_position, data }
    }
}
