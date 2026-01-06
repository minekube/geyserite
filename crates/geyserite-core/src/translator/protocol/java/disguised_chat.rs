//! Java disguised chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//!
//! Handles disguised chat messages - system messages that look like player chat.

use bedrock_protocol_rs::packet::{TextPacket, TextType};

use geyserite_protocol_java::packets::clientbound::ClientboundDisguisedChatPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java disguised chat packets
///
/// Disguised chat messages appear like player chat but come from the server.
/// They include the sender name in the message formatting.
pub struct JavaDisguisedChatTranslator;

impl PacketTranslator<ClientboundDisguisedChatPacket> for JavaDisguisedChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisguisedChatPacket) {
        // Format the message with sender name
        // TODO: Properly handle chat type formatting based on chat_type ID
        let formatted_message = format!("<{}> {}", packet.sender_name, packet.message);

        let xuid = session.xuid().unwrap_or_default();

        let text_packet = TextPacket {
            text_type: TextType::Chat,
            needs_translation: false,
            source_name: packet.sender_name.clone(),
            message: formatted_message.clone(),
            parameters: vec![],
            xuid,
            platform_chat_id: String::new(),
            filtered_message: String::new(),
        };

        tracing::debug!(
            "Sending disguised chat to Bedrock: {}",
            &formatted_message[..formatted_message.len().min(50)]
        );

        // Send directly using new bedrock-protocol-rs format
        // TODO: Handle post-start-game queueing for new packet format
        session.send_packet(&text_packet);
    }
}
