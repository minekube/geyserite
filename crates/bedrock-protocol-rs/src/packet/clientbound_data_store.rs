//! The server changes the data stores of the client
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataStorePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDataStorePacket.java

use crate::types::DataStoreAction;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 330, internal = true)]
pub struct ClientboundDataStorePacket {
    pub updates: Vec<DataStoreAction>,
}
