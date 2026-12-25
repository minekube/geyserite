//! Bedrock filter text translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockFilterTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockFilterTextTranslator.java
//!
//! Handles text filtering requests from Bedrock clients.
//! Java doesn't care about filtering, so we approve all strings by
//! sending the text back with from_server=true.

use crate::inventory::{ContainerType, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::inventory::anvil;
use crate::translator::PacketTranslator;

/// Bedrock filter text packet
#[derive(Debug, Clone)]
pub struct ServerboundFilterTextPacket {
    /// Text to filter
    pub text: String,
    /// Whether this is from a server
    pub from_server: bool,
}

/// Translator for Bedrock filter text packets
///
/// Used to send strings to the server and filter out unwanted words.
/// Java doesn't care about filtering, so we approve all strings by
/// sending the text back with from_server=true.
pub struct BedrockFilterTextTranslator;

impl PacketTranslator<ServerboundFilterTextPacket> for BedrockFilterTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundFilterTextPacket) {
        let _turn = session.inventory_turn();
        let open = session.open_inventory();
        let kind = open.as_ref().and_then(|holder| holder.inventory().container_type());
        match (open, kind) {
            // We don't want to be able to rename in the cartography table
            (_, Some(ContainerType::Cartography)) => {}
            (Some(holder), Some(ContainerType::Anvil)) => {
                let name = anvil::rename(session, &holder, &packet.text);
                log_anvil_rename(packet.text.len(), name.len());
                session.send_filter_text_response(name);
                // Refreshes the cost
                InventoryHolderRef::Container(holder).update_slot(session, 1);
            }
            _ => {
                log_filter_text_approved(packet.text.len());
                session.send_filter_text_response(packet.text);
            }
        }
    }
}

/// Rename and filter text are arbitrary player input; diagnostics retain lengths only.
pub(crate) fn log_anvil_rename(request_len: usize, response_len: usize) {
    tracing::trace!("Anvil rename (request_len={request_len}, response_len={response_len}, content=redacted)");
}

pub(crate) fn log_filter_text_approved(response_len: usize) {
    tracing::trace!("Filter text approved (response_len={response_len}, content=redacted)");
}

impl BedrockFilterTextTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockFilterTextTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_text() {
        let packet = ServerboundFilterTextPacket {
            text: "Hello world".to_string(),
            from_server: false,
        };
        assert!(!packet.from_server);
    }

}
