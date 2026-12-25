//! Set difficulty packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDifficultyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetDifficultyPacket.java

use crate::wire::prelude::*;

/// The difficulty of the world, 0 (peaceful) to 3 (hard)
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 60, internal = true)]
pub struct SetDifficultyPacket {
    #[wire(VarUint)]
    pub difficulty: i32,
}
