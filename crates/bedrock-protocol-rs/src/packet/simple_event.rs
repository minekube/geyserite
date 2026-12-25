//! Switches commands on or off, or unlocks a world template
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SimpleEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SimpleEventPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum SimpleEventType {
        None = 0,
        EnableCommands = 1,
        DisableCommands = 2,
        UnlockWorldTemplateSettings = 3,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 64, internal = true)]
pub struct SimpleEventPacket {
    #[wire(U16Le)]
    pub event: SimpleEventType,
}
