//! Java open screen translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java

use crate::inventory::ContainerType;
use crate::session::GeyserSession;
use crate::translator::text::convert_to_plain_text;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundOpenScreenPacket;

/// Translator for Java open screen packets
pub struct JavaOpenScreenTranslator;

impl PacketTranslator<ClientboundOpenScreenPacket> for JavaOpenScreenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenScreenPacket) {
        log_open_screen(packet.container_id, packet.container_type, packet.title.len());

        // Window ID 0 is the player inventory, which is always open
        if packet.container_id == 0 {
            return;
        }

        // Convert protocol container type to internal ContainerType
        let container_type = match ContainerType::from_id(packet.container_type) {
            Some(ct) => ct,
            None => {
                tracing::warn!(
                    "Unknown container type {} in OpenScreenPacket",
                    packet.container_type
                );
                return;
            }
        };

        // Close any open forms
        session.close_form();

        // Get the translator for this container type
        let registry = session.inventory_translator_registry();
        let translator = registry.get(Some(container_type));

        // Create the new inventory
        let title = convert_to_plain_text(&packet.title);
        let inventory = translator.create_inventory(
            session,
            title,
            packet.container_id,
            container_type,
        );

        // Check if we can reuse the current inventory
        let can_reuse = {
            let current_holder = session.open_inventory();
            if let Some(ref holder) = *current_holder {
                let current_inv = holder.inventory();
                translator.can_reuse_inventory(session, &inventory, &*current_inv)
            } else {
                false
            }
        };

        if can_reuse {
            // Reuse existing inventory
            tracing::debug!("Reusing existing inventory for container {}", packet.container_id);
            // Update the inventory contents when they're sent
            return;
        }

        // Close current inventory if one is open
        let had_open_inventory = {
            let current = session.open_inventory();
            current.is_some()
        };
        if had_open_inventory {
            session.close_current_inventory(true);
        }

        // Open the new inventory
        session.open_new_inventory(inventory, translator);
    }
}

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_open_screen(container_id: i32, container_type: i32, title_len: usize) {
    tracing::debug!(
        "OpenScreen container_id={container_id} container_type={container_type} title_len={title_len}"
    );
}

impl JavaOpenScreenTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenScreenTranslator {
    fn default() -> Self {
        Self::new()
    }
}
