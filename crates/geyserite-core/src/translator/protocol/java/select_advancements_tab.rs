//! Java select advancements tab translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java
//!
//! Indicates that the client should open a particular advancement tab.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSelectAdvancementsTabPacket;

pub struct JavaSelectAdvancementsTabTranslator;

impl PacketTranslator<ClientboundSelectAdvancementsTabPacket> for JavaSelectAdvancementsTabTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectAdvancementsTabPacket) {
        session.advancements_cache().select_category(session, packet.tab_id);
    }
}
