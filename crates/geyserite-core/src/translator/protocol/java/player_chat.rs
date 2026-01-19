//! Java player chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java
//!
//! This translator handles chat messages from players (signed chat).

use crate::session::cache::ChatDecorationParameter;
use crate::session::GeyserSession;
use crate::translator::text::{convert_message, get_translation};
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundPlayerChatPacket;
pub use geyserite_protocol_java::packets::{ChatTypeHolder, ChatFilterType, MessageSignature};

/// Translator for Java player chat packets
pub struct JavaPlayerChatTranslator;

impl PacketTranslator<ClientboundPlayerChatPacket> for JavaPlayerChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerChatPacket) {
        let locale = session.locale();

        // Get the message content - prefer unsigned if available
        let message = packet.unsigned_content.as_ref().unwrap_or(&packet.content);
        let message_content = convert_message(message, &locale);

        // Extract chat type ID from holder
        let chat_type_id = match &packet.chat_type {
            ChatTypeHolder::Id(id) => *id,
            ChatTypeHolder::Custom(_) => 0, // Default to regular chat for custom types
        };

        // Extract sender name from JSON component
        let sender_name = convert_message(&packet.name, &locale);

        // Extract target name if present
        let target_name = packet
            .target_name
            .as_ref()
            .map(|t| convert_message(t, &locale))
            .unwrap_or_default();

        // Format message using ChatType decoration from registry
        let (formatted_message, is_whisper) = {
            let registry = session.registry_cache().read();
            if let Some(chat_type) = registry.chat_type_by_id(chat_type_id) {
                let formatted = format_with_decoration(
                    &chat_type.chat.translation_key,
                    &chat_type.chat.parameters,
                    &sender_name,
                    &message_content,
                    &target_name,
                    &locale,
                );
                // Determine if whisper by checking the translation key
                let is_whisper = chat_type.chat.translation_key.contains("incoming")
                    || chat_type.chat.translation_key.contains("outgoing");
                (formatted, is_whisper)
            } else {
                // Fallback: check hardcoded chat type IDs
                // Standard chat types: 0 = chat, 2 = msg_command_incoming, 3 = msg_command_outgoing
                let is_whisper = chat_type_id == 2 || chat_type_id == 3;
                let formatted = format!("<{}> {}", sender_name, message_content);
                (formatted, is_whisper)
            }
        };

        // Send to Bedrock client
        send_text_packet(session, &sender_name, &formatted_message, is_whisper);
    }
}

/// Format a message using a chat decoration pattern
///
/// Chat decorations use translation keys like "chat.type.text" which translate to
/// patterns like "<%s> %s". The parameters specify which values to substitute.
fn format_with_decoration(
    translation_key: &str,
    parameters: &[ChatDecorationParameter],
    sender: &str,
    content: &str,
    target: &str,
    locale: &str,
) -> String {
    // Get the translation pattern (e.g., "<%s> %s" for "chat.type.text")
    let pattern = get_translation(translation_key, locale);

    // If no translation found, use fallback format
    if pattern == translation_key {
        return match parameters.len() {
            0 => content.to_string(),
            1 => get_param_value(parameters.first(), sender, content, target).to_string(),
            2 => format!(
                "{} {}",
                get_param_value(parameters.first(), sender, content, target),
                get_param_value(parameters.get(1), sender, content, target)
            ),
            _ => format!(
                "{} {} {}",
                get_param_value(parameters.first(), sender, content, target),
                get_param_value(parameters.get(1), sender, content, target),
                get_param_value(parameters.get(2), sender, content, target)
            ),
        };
    }

    // Build arguments list in order specified by parameters
    let args: Vec<&str> = parameters
        .iter()
        .map(|p| match p {
            ChatDecorationParameter::Sender => sender,
            ChatDecorationParameter::Content => content,
            ChatDecorationParameter::Target => target,
        })
        .collect();

    // Substitute %s format specifiers in order
    let mut result = pattern.to_string();
    for arg in args {
        if let Some(pos) = result.find("%s") {
            result.replace_range(pos..pos + 2, arg);
        }
    }

    result
}

/// Get the value for a parameter
fn get_param_value<'a>(
    param: Option<&ChatDecorationParameter>,
    sender: &'a str,
    content: &'a str,
    target: &'a str,
) -> &'a str {
    match param {
        Some(ChatDecorationParameter::Sender) => sender,
        Some(ChatDecorationParameter::Content) => content,
        Some(ChatDecorationParameter::Target) => target,
        None => "",
    }
}

/// Send a text packet to the Bedrock client
fn send_text_packet(session: &GeyserSession, sender: &str, message: &str, is_whisper: bool) {
    use bedrock_protocol_rs::packet::{TextPacket, TextType};

    let text_type = if is_whisper {
        TextType::Whisper
    } else {
        TextType::Chat
    };

    let packet = TextPacket {
        text_type,
        needs_translation: false,
        source_name: sender.to_string(),
        message: message.to_string(),
        parameters: vec![],
        xuid: String::new(),
        platform_chat_id: String::new(),
        filtered_message: String::new(),
    };

    session.send_packet(&packet);
}

impl JavaPlayerChatTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaPlayerChatTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_with_decoration_regular_chat() {
        // Test "chat.type.text" pattern: "<%s> %s" with [SENDER, CONTENT]
        let params = vec![ChatDecorationParameter::Sender, ChatDecorationParameter::Content];
        let result = format_with_decoration(
            "chat.type.text",
            &params,
            "Steve",
            "Hello world!",
            "",
            "en_US",
        );
        assert_eq!(result, "<Steve> Hello world!");
    }

    #[test]
    fn test_format_with_decoration_emote() {
        // Test "chat.type.emote" pattern: "* %s %s" with [SENDER, CONTENT]
        let params = vec![ChatDecorationParameter::Sender, ChatDecorationParameter::Content];
        let result = format_with_decoration(
            "chat.type.emote",
            &params,
            "Steve",
            "waves",
            "",
            "en_US",
        );
        assert_eq!(result, "* Steve waves");
    }

    #[test]
    fn test_format_with_decoration_unknown_key() {
        // Test fallback when translation key not found
        let params = vec![ChatDecorationParameter::Sender, ChatDecorationParameter::Content];
        let result = format_with_decoration(
            "unknown.key",
            &params,
            "Steve",
            "Hello",
            "",
            "en_US",
        );
        // Falls back to parameter-based format
        assert_eq!(result, "Steve Hello");
    }

    #[test]
    fn test_get_param_value() {
        assert_eq!(get_param_value(Some(&ChatDecorationParameter::Sender), "Steve", "Hello", "Alex"), "Steve");
        assert_eq!(get_param_value(Some(&ChatDecorationParameter::Content), "Steve", "Hello", "Alex"), "Hello");
        assert_eq!(get_param_value(Some(&ChatDecorationParameter::Target), "Steve", "Hello", "Alex"), "Alex");
        assert_eq!(get_param_value(None, "Steve", "Hello", "Alex"), "");
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundPlayerChatPacket {
            global_index: 1,
            sender: uuid::Uuid::new_v4(),
            index: 1,
            message_signature: None,
            content: "Hello!".to_string(),
            timestamp: 0,
            salt: 0,
            last_seen_messages: vec![],
            unsigned_content: None,
            filter_mask: ChatFilterType::PassThrough,
            chat_type: ChatTypeHolder::Id(0),
            name: "Steve".to_string(),
            target_name: None,
        };

        assert_eq!(packet.content, "Hello!");
        assert_eq!(packet.name, "Steve");
    }
}
