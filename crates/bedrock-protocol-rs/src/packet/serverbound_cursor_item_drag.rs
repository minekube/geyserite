//! The player starts or stops to drag an item over slots
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundCursorItemDragPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundCursorItemDragPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum CursorItemDragState {
        Start = 0,
        Stop = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 358, internal = true)]
pub struct ServerboundCursorItemDragPacket {
    #[wire(U8)]
    pub state: CursorItemDragState,
}
