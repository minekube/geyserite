//! Hides the title and subtitle
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaClearTitlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaClearTitlesTranslator.java

use bedrock_protocol_rs::packet::SetTitlePacket;
use geyserite_protocol_java::packets::clientbound::ClientboundClearTitlesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaClearTitlesTranslator;

impl PacketTranslator<ClientboundClearTitlesPacket> for JavaClearTitlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundClearTitlesPacket) {
        session.send_packet(&SetTitlePacket::clear());
        if packet.reset {
            session.world_cache().reset_title_times(session);
        }
    }
}
