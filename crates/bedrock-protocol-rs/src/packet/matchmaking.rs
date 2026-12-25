//! The client looks for a game on another server
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundMatchmakingStatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundMatchmakingStatePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundMatchmakingCancelPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundMatchmakingCancelPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum MatchmakingState {
        Idle = 0,
        Matchmaking = 1,
        MatchFound = 2,
        Canceled = 3,
        PlayerLeftParty = 4,
        PlayerLeftServer = 5,
        ServerShutdown = 6,
        TimedOut = 7,
        RequeueAsParty = 8,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct MatchmakingStateOptions {
    pub triggering_player_name: Option<String>,
    pub triggered_by_local_player: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 353, internal = true)]
pub struct ClientboundMatchmakingStatePacket {
    #[wire(U8)]
    pub state: MatchmakingState,
    pub destination_name: String,
    pub options: Option<MatchmakingStateOptions>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 356, internal = true)]
pub struct ServerboundMatchmakingCancelPacket {}
