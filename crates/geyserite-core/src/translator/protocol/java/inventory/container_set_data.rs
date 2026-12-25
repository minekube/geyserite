//! Java container set data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetDataTranslator.java

pub use geyserite_protocol_java::packets::ClientboundContainerSetDataPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Updates a single property of an inventory (progress bars, levels, etc.)
pub struct JavaContainerSetDataTranslator;

impl PacketTranslator<ClientboundContainerSetDataPacket> for JavaContainerSetDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetDataPacket) {
        let _turn = session.inventory_turn();
        let holder = session.get_inventory(packet.container_id);
        if let Some(container) = holder.as_ref().and_then(|holder| holder.container()) {
            container.update_property(session, packet.property, packet.value);
        }
    }
}

impl JavaContainerSetDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerSetDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}
