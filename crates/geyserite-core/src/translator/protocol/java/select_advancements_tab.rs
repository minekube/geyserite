//! Java select advancements tab translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java

use geyserite_protocol_java::packets::ClientboundSelectAdvancementsTabPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSelectAdvancementsTabTranslator;

impl PacketTranslator<ClientboundSelectAdvancementsTabPacket> for JavaSelectAdvancementsTabTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectAdvancementsTabPacket) {
        session.advancements_cache().set_current_category(session, packet.tab_id);
    }
}
