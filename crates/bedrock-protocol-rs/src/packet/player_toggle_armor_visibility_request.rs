//! The player hides or shows their armor
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerToggleArmorVisibilityRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerToggleArmorVisibilityRequestPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 364, internal = true)]
pub struct PlayerToggleArmorVisibilityRequestPacket {
    pub hide_armor: bool,
}
