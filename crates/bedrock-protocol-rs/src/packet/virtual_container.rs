//! A container without a block or an entity
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/VirtualContainerOpenPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/VirtualContainerOpenPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/VirtualContainerClosePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/VirtualContainerClosePacket.java

use crate::types::ItemData;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 366, internal = true)]
pub struct VirtualContainerOpenPacket {
    pub container_id: u8,
    #[wire(VarUlong)]
    pub session_id: u64,
    pub title: String,
    #[wire(List<NetworkItemStack>)]
    pub slots: Vec<ItemData>,
}

wire_enum! {
    pub enum VirtualContainerCloseKind {
        Request = 0,
        Closed = 1,
        Confirmed = 2,
    }
}

wire_enum! {
    pub enum VirtualContainerCloseCause {
        Unknown = 0,
        UserClosed = 1,
        ServerRequested = 2,
        UserBusy = 3,
        ClientNotReady = 4,
        InvalidContents = 5,
        UiCreationFailed = 6,
        UiCancelled = 7,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 367, internal = true)]
pub struct VirtualContainerClosePacket {
    #[wire(VarUlong)]
    pub session_id: u64,
    #[wire(U8)]
    pub kind: VirtualContainerCloseKind,
    #[wire(U8)]
    pub cause: VirtualContainerCloseCause,
}
