//! Java disguised chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//!
//! Handles disguised chat messages - system messages that look like player chat.

use bedrock_protocol_rs::packet::{TextPacket, TextType};

use geyserite_protocol_java::packets::clientbound::ClientboundDisguisedChatPacket;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java disguised chat packets
///
/// Disguised chat messages appear like player chat but come from the server.
/// They include the sender name in the message formatting.
///
/// Full implementation (matching Java's MessageTranslator.handleChatPacket) would:
/// 1. Look up the ChatType from registry using chat_type ID
/// 2. Apply the ChatType's decoration with SENDER, CONTENT, TARGET parameters
/// 3. Use proper translatable component formatting
///
/// For now, we use a simplified chat format: "<sender> message"
pub struct JavaDisguisedChatTranslator;

impl PacketTranslator<ClientboundDisguisedChatPacket> for JavaDisguisedChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisguisedChatPacket) {
        let locale = session.locale();

        // Convert sender name from JSON component to plain text
        let sender_name = convert_message(&packet.sender_name, &locale);

        // Convert message content from JSON component
        let message_content = convert_message(&packet.message, &locale);

        // Format as chat message
        // The Java implementation uses ChatType decorations, but we simplify to "<sender> message"
        // Common chat types:
        // - chat.type.text: "<%s> %s" (standard chat)
        // - chat.type.announcement: "[%s] %s" (announcements)
        // - chat.type.emote: "* %s %s" (emotes)
        //
        // Full implementation would look up chat_type in registry and apply proper formatting
        let formatted_message = format!("<{}> {}", sender_name, message_content);

        let xuid = session.xuid().unwrap_or_default();

        let text_packet = TextPacket {
            text_type: TextType::Chat,
            needs_translation: false,
            source_name: sender_name.clone(),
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

        session.send_packet(&text_packet);
    }
}
