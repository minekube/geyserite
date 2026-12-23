//! Java disguised chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaDisguisedChatTranslator.java
//!
//! Handles disguised chat messages - system messages that look like player chat.

use bedrock_protocol_rs::packet::{TextPacket, TextType};

use geyserite_protocol_java::packets::clientbound::ClientboundDisguisedChatPacket;
use geyserite_protocol_java::packets::ChatTypeHolder;

use crate::session::cache::ChatDecorationParameter;
use crate::session::GeyserSession;
use crate::translator::text::{convert_message, get_translation};
use crate::translator::PacketTranslator;

/// Translates Java disguised chat packets
///
/// Disguised chat messages appear like player chat but come from the server.
/// They include the sender name in the message formatting.
///
/// Uses the ChatType registry to properly format messages according to server-defined
/// chat types (regular chat, whispers, emotes, announcements, etc.).
pub struct JavaDisguisedChatTranslator;

impl PacketTranslator<ClientboundDisguisedChatPacket> for JavaDisguisedChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisguisedChatPacket) {
        let locale = session.locale();

        let chat_type_id = match packet.chat_type {
            ChatTypeHolder::Id(id) => id,
            // Like JavaPlayerChatTranslator: the regular chat for types sent along
            ChatTypeHolder::Custom(_) => 0,
        };

        // Convert sender name from JSON component to plain text
        let sender_name = convert_message(&packet.sender_name, &locale);

        // Convert message content from JSON component
        let message_content = convert_message(&packet.message, &locale);

        // Convert target name if present
        let target_name = packet
            .target_name
            .as_ref()
            .map(|t| convert_message(t, &locale))
            .unwrap_or_default();

        // Format message using ChatType decoration from registry
        let formatted_message = {
            let registry = session.registry_cache().read();
            if let Some(chat_type) = registry.chat_type_by_id(chat_type_id) {
                // Apply chat decoration formatting
                format_with_decoration(
                    &chat_type.chat.translation_key,
                    &chat_type.chat.parameters,
                    &sender_name,
                    &message_content,
                    &target_name,
                    &locale,
                )
            } else {
                // Fallback: simple format if chat type not found
                tracing::debug!("Chat type {} not found in registry, using fallback format", chat_type_id);
                format!("<{}> {}", sender_name, message_content)
            }
        };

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

        log_disguised_chat_send(formatted_message.len());

        session.send_packet(&text_packet);
    }
}

/// Chat content may include names, addresses, or arbitrary player text; never preview it.
pub(crate) fn log_disguised_chat_send(message_len: usize) {
    tracing::debug!("Sending disguised chat to Bedrock (message_len={message_len}, content=redacted)");
}

/// Format a message using a chat decoration pattern
///
/// Chat decorations use translation keys like "chat.type.text" which translate to
/// patterns like "<%s> %s". The parameters specify which values to substitute:
/// - SENDER: The sender's display name
/// - CONTENT: The message content
/// - TARGET: The target's name (for whispers/team messages)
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

    // If no translation found, use the translation key as-is or fallback
    if pattern == translation_key {
        // No translation - use fallback format based on parameter count
        return match parameters.len() {
            0 => content.to_string(),
            1 => format!("{}", get_param_value(parameters.first(), sender, content, target)),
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
