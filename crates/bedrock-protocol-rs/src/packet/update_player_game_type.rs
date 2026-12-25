//! The game mode of another player
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdatePlayerGameTypePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdatePlayerGameTypePacket.java

use super::start_game::GameType;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 151, internal = true)]
pub struct UpdatePlayerGameTypePacket {
    #[wire(VarInt)]
    pub game_type: GameType,
    #[wire(VarLong)]
    pub entity_id: i64,
    #[wire(VarUlong)]
    pub tick: u64,
}
