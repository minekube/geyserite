//! Remembers the links of the server for the server links dialog
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundServerLinksPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaServerLinksTranslator;

impl PacketTranslator<ClientboundServerLinksPacket> for JavaServerLinksTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundServerLinksPacket) {
        session.set_server_links(packet.links);
    }
}
