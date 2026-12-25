//! Shows a text above the hotbar
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetActionBarTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetActionBarTextTranslator.java

use bedrock_protocol_rs::packet::SetTitlePacket;
use geyserite_protocol_java::packets::clientbound::ClientboundSetActionBarTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

pub struct JavaSetActionBarTextTranslator;

impl PacketTranslator<ClientboundSetActionBarTextPacket> for JavaSetActionBarTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetActionBarTextPacket) {
        let text = convert_message(&packet.text, &session.locale());
        session.send_packet(&SetTitlePacket::actionbar(text));
    }
}
