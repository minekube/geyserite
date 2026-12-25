//! The client starts or ends a loading screen
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundLoadingScreenPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundLoadingScreenPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum LoadingScreenType {
        Unknown = 0,
        StartLoadingScreen = 1,
        EndLoadingScreen = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 312, internal = true)]
pub struct ServerboundLoadingScreenPacket {
    #[wire(VarInt)]
    pub screen_type: LoadingScreenType,
    #[wire(Opt<I32Le>)]
    pub loading_screen_id: Option<i32>,
}
