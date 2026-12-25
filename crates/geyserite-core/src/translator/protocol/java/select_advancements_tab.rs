//! Opens a category of advancements that the server has selected
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java

pub use geyserite_protocol_java::packets::ClientboundSelectAdvancementsTabPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSelectAdvancementsTabTranslator;

impl PacketTranslator<ClientboundSelectAdvancementsTabPacket> for JavaSelectAdvancementsTabTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectAdvancementsTabPacket) {
        session.advancements_cache().select_category(session, packet.tab_id);
    }
}
