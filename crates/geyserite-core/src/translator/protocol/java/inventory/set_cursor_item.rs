//! Java set cursor item translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetCursorItemTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaSetCursorItemTranslator.java

pub use geyserite_protocol_java::packets::ClientboundSetCursorItemPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Sets the item that is being dragged
pub struct JavaSetCursorItemTranslator;

impl PacketTranslator<ClientboundSetCursorItemPacket> for JavaSetCursorItemTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetCursorItemPacket) {
        let _turn = session.inventory_turn();
        session.set_cursor(session.item_from_java(&packet.item));
        inventory_utils::update_cursor(session);
    }
}

impl JavaSetCursorItemTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetCursorItemTranslator {
    fn default() -> Self {
        Self::new()
    }
}
