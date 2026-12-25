//! Forms that resource packs define
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUIShowScreenPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUIShowScreenPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUICloseScreenPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUICloseScreenPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUIReloadPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDataDrivenUIReloadPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 333, internal = true)]
pub struct ClientboundDataDrivenUIShowScreenPacket {
    pub screen_id: String,
    /// Tells apart the open forms, since 944
    #[since(944)]
    #[wire(I32Le)]
    pub form_id: i32,
    #[since(944)]
    #[wire(Opt<I32Le>)]
    pub data_instance_id: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 334, internal = true)]
pub struct ClientboundDataDrivenUICloseScreenPacket {
    /// Nothing closes every form. Since 944
    #[since(944)]
    #[wire(Opt<I32Le>)]
    pub form_id: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 335, internal = true)]
pub struct ClientboundDataDrivenUIReloadPacket {}
