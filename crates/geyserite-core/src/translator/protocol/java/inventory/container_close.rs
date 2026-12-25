//! Java container close translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerCloseTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerCloseTranslator.java

pub use geyserite_protocol_java::packets::ClientboundContainerClosePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Java container close packets
pub struct JavaContainerCloseTranslator;

impl PacketTranslator<ClientboundContainerClosePacket> for JavaContainerCloseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerClosePacket) {
        let _turn = session.inventory_turn();
        // Sometimes the server can request a window close of ID 0... when the window isn't even
        // open. Don't confirm in this instance
        let current = session.current_inventory();
        if let Some(holder) = &current {
            let is_book = holder
                .container()
                .is_some_and(|container| container.inventory().is_virtual_lectern());
            if packet.container_id == 0 && is_book {
                inventory_utils::close_inventory(session, Some(holder), true);
                return;
            }
        }
        let confirm = current.is_some_and(|holder| holder.java_id() == packet.container_id);
        inventory_utils::close_inventory_by_id(session, packet.container_id, confirm);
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
