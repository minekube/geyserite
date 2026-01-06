//! Java open screen translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java

use crate::inventory::ContainerType;
use crate::session::GeyserSession;
use crate::translator::inventory::{InventoryTranslator, InventoryTranslatorRegistry};
use crate::translator::text::convert_to_plain_text;
use crate::translator::PacketTranslator;

/// Packet for opening a container screen
#[derive(Debug, Clone)]
pub struct ClientboundOpenScreenPacket {
    /// The container ID
    pub container_id: i32,
    /// The container type
    pub container_type: ContainerType,
    /// The window title
    pub title: String,
}

/// Translator for Java open screen packets
pub struct JavaOpenScreenTranslator;

impl PacketTranslator<ClientboundOpenScreenPacket> for JavaOpenScreenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenScreenPacket) {
        tracing::debug!("OpenScreen: {:?}", packet);

        // Window ID 0 is the player inventory, which is always open
        if packet.container_id == 0 {
            return;
        }

        // Close any open forms
        session.close_form();

        // Get the translator for this container type
        let registry = session.inventory_translator_registry();
        let translator = registry.get(Some(packet.container_type));

        // Create the new inventory
        let title = convert_to_plain_text(&packet.title);
        let inventory = translator.create_inventory(
            session,
            title,
            packet.container_id,
            packet.container_type,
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
