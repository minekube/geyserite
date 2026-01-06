//! Java player chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaPlayerChatTranslator.java
//!
//! This translator handles chat messages from players (signed chat).

use uuid::Uuid;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java player chat packet
///
/// Contains signed player chat messages with chat type information.
#[derive(Debug, Clone)]
pub struct ClientboundPlayerChatPacket {
    /// The sender's UUID
    pub sender: Uuid,
    /// Message index
    pub index: i32,
    /// Message signature (optional)
    pub message_signature: Option<Vec<u8>>,
    /// The actual chat content
    pub content: String,
    /// Unsigned content (if different from signed)
    pub unsigned_content: Option<String>,
    /// Timestamp
    pub timestamp: i64,
    /// Salt for verification
    pub salt: i64,
    /// Previous messages for verification
    pub previous_messages: Vec<Vec<u8>>,
    /// Chat type information
    pub chat_type: ChatTypeInfo,
}

/// Chat type information for formatting
#[derive(Debug, Clone)]
pub struct ChatTypeInfo {
    /// Chat type ID
    pub chat_type_id: i32,
    /// Target name (for whispers, etc.)
    pub target_name: Option<String>,
    /// Sender's display name
    pub sender_name: String,
}

/// Translator for Java player chat packets
pub struct JavaPlayerChatTranslator;

impl PacketTranslator<ClientboundPlayerChatPacket> for JavaPlayerChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerChatPacket) {
        // Get the message content - prefer unsigned if available
        let message = packet.unsigned_content.as_ref().unwrap_or(&packet.content);

        // Determine if this is a whisper
        let is_whisper = packet.chat_type.chat_type_id == 1 || packet.chat_type.chat_type_id == 2;

        // Send to Bedrock client
        send_text_packet(session, &packet.chat_type.sender_name, message, is_whisper);
    }
}

/// Format a chat message based on its type
fn format_chat_message(
    sender: &str,
    message: &str,
    target: Option<&str>,
    chat_type_id: i32,
) -> String {
    match chat_type_id {
        0 => {
            // Regular chat: <name> message
            format!("<{}> {}", sender, message)
        }
        1 => {
            // Whisper incoming: [name -> You] message
            format!("[{} -> You] {}", sender, message)
        }
        2 => {
            // Whisper outgoing: [You -> name] message
            if let Some(target) = target {
                format!("[You -> {}] {}", target, message)
            } else {
                format!("[You -> ???] {}", message)
            }
        }
        3 => {
            // Emote/action: * name action
            format!("* {} {}", sender, message)
        }
        4 => {
            // Team message: [Team] <name> message
            format!("[Team] <{}> {}", sender, message)
        }
        5 => {
            // Team whisper: [name -> Team] message
            format!("[{} -> Team] {}", sender, message)
        }
        _ => {
            // Default format
            format!("<{}> {}", sender, message)
        }
    }
}

/// Send a text packet to the Bedrock client
fn send_text_packet(session: &GeyserSession, sender: &str, message: &str, is_whisper: bool) {
    use bedrockrs_proto::v786::enums::TextPacketType;
    use bedrockrs_proto::v786::packets::TextPacket;
    use bedrockrs_proto::v786::GamePackets;

    let message_type = if is_whisper {
        TextPacketType::Whisper {
            player_name: sender.to_string(),
            message: message.to_string(),
        }
    } else {
        TextPacketType::Chat {
            player_name: sender.to_string(),
            message: message.to_string(),
        }
    };

    let packet = TextPacket {
        message_type,
        localize: false,
        sender_xuid: String::new(),
        platform_id: String::new(),
        filtered_message: String::new(),
    };

    session.queue_upstream_packet(GamePackets::Text(packet));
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
    fn test_format_chat_regular() {
        let result = format_chat_message("Steve", "Hello world!", None, 0);
        assert_eq!(result, "<Steve> Hello world!");
    }

    #[test]
    fn test_format_chat_whisper() {
        let result = format_chat_message("Steve", "Secret message", None, 1);
        assert_eq!(result, "[Steve -> You] Secret message");
    }

    #[test]
    fn test_format_chat_emote() {
        let result = format_chat_message("Steve", "waves", None, 3);
        assert_eq!(result, "* Steve waves");
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundPlayerChatPacket {
            sender: Uuid::new_v4(),
            index: 1,
            message_signature: None,
            content: "Hello!".to_string(),
            unsigned_content: None,
            timestamp: 0,
            salt: 0,
            previous_messages: vec![],
            chat_type: ChatTypeInfo {
                chat_type_id: 0,
                target_name: None,
                sender_name: "Steve".to_string(),
            },
        };

        assert_eq!(packet.content, "Hello!");
        assert_eq!(packet.chat_type.sender_name, "Steve");
    }
}
