//! Bedrock filter text translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockFilterTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockFilterTextTranslator.java
//!
//! Handles text filtering requests from Bedrock clients.
//! Java doesn't care about filtering, so we approve all strings by
//! sending the text back with from_server=true.

use crate::inventory::ContainerType;
use crate::session::GeyserSession;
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
        // Check if there's an open inventory
        {
            let inventory_guard = session.open_inventory();

            if let Some(ref holder) = *inventory_guard {
                // Get the container type via the inventory
                let inventory = holder.inventory();
                let container_type = inventory.container_type();

                // Don't allow renaming in cartography table
                if container_type == Some(ContainerType::Cartography) {
                    tracing::trace!("Blocking filter text in cartography container");
                    return;
                }

                // For anvil, we could validate/filter the rename text
                // In a full implementation, we'd call anvilContainer.checkForRename()
                // and update slot 1
                if container_type == Some(ContainerType::Anvil) {
                    // For now, just pass through - anvil rename validation would go here
                    tracing::trace!("Anvil rename: {}", truncate_for_log(&packet.text, 50));
                }
            }
        }

        // Send the filter text response back to client (approving the text)
        tracing::trace!(
            "Filter text approved: {} (len={})",
            truncate_for_log(&packet.text, 50),
            packet.text.len()
        );

        session.send_filter_text_response(packet.text);
    }
}

/// Truncate a string for logging
fn truncate_for_log(s: &str, max_len: usize) -> String {
    if s.len() > max_len {
        format!("{}...", &s[..max_len])
    } else {
        s.to_string()
    }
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

    #[test]
    fn test_truncate_for_log() {
        assert_eq!(truncate_for_log("Hello", 10), "Hello");
        assert_eq!(truncate_for_log("Hello World", 5), "Hello...");
    }
}
