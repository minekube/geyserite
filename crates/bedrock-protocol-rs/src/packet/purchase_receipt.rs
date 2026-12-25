//! What the player has bought in the store
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PurchaseReceiptPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PurchaseReceiptPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 92, internal = true)]
pub struct PurchaseReceiptPacket {
    #[wire(List<MaxString<{ 128 * 1024 }>>)]
    pub receipts: Vec<String>,
}
