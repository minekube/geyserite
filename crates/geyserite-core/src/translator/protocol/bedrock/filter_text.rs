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
use crate::translator::text::MessageTranslator;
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
        // The response text - may be modified for anvil renames
        let response_text;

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

                // Handle anvil renaming
                if container_type == Some(ContainerType::Anvil) {
                    // Process the anvil rename and get the corrected text
                    response_text = check_anvil_rename(session, holder, &packet.text);

                    // Update slot 1 (the result preview slot) to show the renamed item
                    holder.update_slot(session, 1);

                    tracing::trace!(
                        "Anvil rename: '{}' -> '{}'",
                        truncate_for_log(&packet.text, 30),
                        truncate_for_log(&response_text, 30)
                    );

                    // Send the corrected text back to client
                    session.send_filter_text_response(response_text);
                    return;
                }
            }

            // Not an anvil - use original text
            response_text = packet.text;
        }

        // Send the filter text response back to client (approving the text)
        tracing::trace!(
            "Filter text approved: {} (len={})",
            truncate_for_log(&response_text, 50),
            response_text.len()
        );

        session.send_filter_text_response(response_text);
    }
}

/// Check and process an anvil rename
///
/// Ported from: AnvilContainer.checkForRename() in Java Geyser.
///
/// This method:
/// 1. Gets the input item's original custom name
/// 2. Compares plain text versions to determine if it's actually a rename
/// 3. Sends the appropriate rename packet to Java server
/// 4. Returns the corrected text to send back to Bedrock
fn check_anvil_rename(
    session: &GeyserSession,
    holder: &crate::inventory::InventoryHolder,
    rename: &str,
) -> String {
    let inventory = holder.inventory();

    // Store the raw rename text as received from Bedrock (Java's `AnvilContainer.newName`).
    inventory.set_anvil_rename_text(Some(rename.to_string()));
    inventory.set_anvil_use_java_level_cost(false);

    // Get the input item from slot 0
    let input_item = inventory.get_item(0);

    // Get the original item name (from custom_name component)
    let original_name = input_item
        .custom_name()
        .map(|name| MessageTranslator::convert_to_plain_text(name))
        .unwrap_or_default();

    // Convert the new name to plain text (Java doesn't allow formatting in anvil)
    let plain_new_name = MessageTranslator::convert_incoming_to_plain_text(rename);

    // Determine what to send to Java and what to return to Bedrock
    let correct_rename = if original_name != plain_new_name {
        // Different name - strip formatting since Java Edition doesn't allow it
        // Send the plain new name to Java server
        session.send_rename_item(&plain_new_name);
        plain_new_name
    } else {
        // Same name - restore original formatting
        // Java Edition sends the original custom name when not actually renaming,
        // or an empty string if there isn't a custom name
        session.send_rename_item(&original_name);

        // Return the original formatted name if it exists, otherwise the input
        input_item
            .custom_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| rename.to_string())
    };

    correct_rename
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
