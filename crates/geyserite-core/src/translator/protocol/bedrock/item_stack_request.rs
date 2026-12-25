//! Bedrock item stack request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java

use bedrock_protocol_rs::packet::ItemStackRequestPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// The packet sent for server-authoritative-style inventory transactions.
pub struct BedrockItemStackRequestTranslator;

impl PacketTranslator<ItemStackRequestPacket> for BedrockItemStackRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ItemStackRequestPacket) {
        let _turn = session.inventory_turn();
        // The client may still send requests for a window that is closed already
        if let Some(holder) = session.current_inventory() {
            session.translate_requests(&holder, &packet.requests);
        }
    }
}

impl BedrockItemStackRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockItemStackRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}
