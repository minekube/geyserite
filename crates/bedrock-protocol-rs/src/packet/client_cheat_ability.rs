//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCheatAbilityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientCheatAbilityPacket.java

use super::UpdateAbilitiesPacket;
use crate::wire::prelude::*;

/// The abilities of a player, sent by the client when cheats are on
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 197, internal = true)]
pub struct ClientCheatAbilityPacket {
    pub abilities: UpdateAbilitiesPacket,
}
