//! Shows a text under the title
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetSubtitleTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetSubtitleTextTranslator.java

use bedrock_protocol_rs::packet::SetTitlePacket;
use geyserite_protocol_java::packets::clientbound::ClientboundSetSubtitleTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

pub struct JavaSetSubtitleTextTranslator;

impl PacketTranslator<ClientboundSetSubtitleTextPacket> for JavaSetSubtitleTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetSubtitleTextPacket) {
        let text = convert_message(&packet.text, &session.locale());
        session.send_packet(&SetTitlePacket::subtitle(text));
    }
}
