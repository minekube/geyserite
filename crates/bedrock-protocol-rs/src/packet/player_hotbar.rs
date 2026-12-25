//! Player hotbar packet
//!
//! Sent to set the player's selected hotbar slot.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerHotbarPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerHotbarPacket.java

use crate::wire::prelude::*;

/// The hotbar slot that the player holds
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 48, internal = true)]
pub struct PlayerHotbarPacket {
    #[wire(VarUint)]
    pub selected_hotbar_slot: i32,
    #[wire(U8)]
    pub container_id: i32,
    pub select_hotbar_slot: bool,
}
