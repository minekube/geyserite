//! Java container close translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerCloseTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerCloseTranslator.java

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Packet for closing a container window
#[derive(Debug, Clone)]
pub struct ClientboundContainerClosePacket {
    /// The container ID to close
    pub container_id: i32,
}

/// Translator for Java container close packets
pub struct JavaContainerCloseTranslator;

impl PacketTranslator<ClientboundContainerClosePacket> for JavaContainerCloseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerClosePacket) {
        // Check if we have an open inventory that matches the ID
        let should_close = {
            let inventory_lock = session.open_inventory();
            if let Some(ref holder) = *inventory_lock {
                // Special handling for window ID 0 (player inventory)
                if packet.container_id == 0 {
                    // Sometimes the server closes window 0 when it isn't open
                    // Skip if not actually the open container
                    false
                } else {
                    // Close if IDs match
                    holder.java_id() == packet.container_id
                }
            } else {
                false
            }
        };

        // Close the current inventory if it matches
        if should_close {
            // Send close to client (send_close = true since server initiated)
            session.close_current_inventory(true);
        }
    }
}

impl JavaContainerCloseTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerCloseTranslator {
    fn default() -> Self {
        Self::new()
    }
}
