//! Chat messages that aren't signed by a player, such as those of the console
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundDisguisedChatPacket;

use crate::session::GeyserSession;
use crate::translator::text::handle_chat_packet;
use crate::translator::PacketTranslator;

pub struct JavaDisguisedChatTranslator;

impl PacketTranslator<ClientboundDisguisedChatPacket> for JavaDisguisedChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisguisedChatPacket) {
        handle_chat_packet(
            session,
            &packet.message,
            &packet.chat_type,
            packet.target_name.as_deref(),
            &packet.sender_name,
            None,
        );
    }
}
