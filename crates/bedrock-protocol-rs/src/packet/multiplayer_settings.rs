//! Switches the multiplayer mode of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MultiplayerSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MultiplayerSettingsPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum MultiplayerMode {
        EnableMultiplayer = 0,
        DisableMultiplayer = 1,
        RefreshJoinCode = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 139, internal = true)]
pub struct MultiplayerSettingsPacket {
    #[wire(VarInt)]
    pub mode: MultiplayerMode,
}
