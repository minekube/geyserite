//! Chat messages of players
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java

pub use geyserite_protocol_java::packets::ClientboundPlayerChatPacket;

use crate::session::GeyserSession;
use crate::translator::text::handle_chat_packet;
use crate::translator::PacketTranslator;

pub struct JavaPlayerChatTranslator;

impl PacketTranslator<ClientboundPlayerChatPacket> for JavaPlayerChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerChatPacket) {
        // The signed content is plain text
        let message = packet
            .unsigned_content
            .unwrap_or_else(|| serde_json::Value::String(packet.content).to_string());
        handle_chat_packet(
            session,
            &message,
            &packet.chat_type,
            packet.target_name.as_deref(),
            &packet.name,
            Some(packet.sender),
        );
    }
}
