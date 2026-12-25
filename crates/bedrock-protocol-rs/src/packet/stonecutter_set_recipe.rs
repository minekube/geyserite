//! The recipe that is selected in a stonecutter
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundStonecutterSetRecipePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundStonecutterSetRecipePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundStonecutterSetRecipePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundStonecutterSetRecipePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 354, internal = true)]
pub struct ServerboundStonecutterSetRecipePacket {
    pub container_id: u8,
    pub recipe_index: i32,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 355, internal = true)]
pub struct ClientboundStonecutterSetRecipePacket {
    #[wire(VarLong)]
    pub player_unique_entity_id: i64,
    pub container_id: u8,
    pub recipe_index: i32,
}
