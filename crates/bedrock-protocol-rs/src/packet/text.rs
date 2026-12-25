//! Text packet for chat messages
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TextPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TextPacket.java
//!
//! This packet demonstrates the Tier 3 override system:
//! - Base serialization (v291-v897): Type first, then needs_translation, then content
//! - Override (v898+): needs_translation first, format type byte, format strings, then content

use bedrock_protocol_macros::BedrockPacket;

/// Text message types
///
/// Ported from: TextPacket.Type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TextType {
    #[default]
    Raw = 0,
    Chat = 1,
    Translation = 2,
    Popup = 3,
    JukeboxPopup = 4,
    Tip = 5,
    System = 6,
    Whisper = 7,
    Announcement = 8,
    WhisperJson = 9,
    Json = 10,
    /// @since v553
    AnnouncementJson = 11,
}

impl TryFrom<u8> for TextType {
    type Error = crate::types::ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(TextType::Raw),
            1 => Ok(TextType::Chat),
            2 => Ok(TextType::Translation),
            3 => Ok(TextType::Popup),
            4 => Ok(TextType::JukeboxPopup),
            5 => Ok(TextType::Tip),
            6 => Ok(TextType::System),
            7 => Ok(TextType::Whisper),
            8 => Ok(TextType::Announcement),
            9 => Ok(TextType::WhisperJson),
            10 => Ok(TextType::Json),
            11 => Ok(TextType::AnnouncementJson),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// v898 format type discriminants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextFormatType {
    /// RAW, TIP, SYSTEM, JSON types - message only
    MessageOnly = 0,
    /// CHAT, WHISPER, ANNOUNCEMENT - author and message
    AuthorAndMessage = 1,
    /// TRANSLATION, POPUP, JUKEBOX_POPUP - message and parameters
    MessageAndParams = 2,
}

impl TextFormatType {
    /// Get the format type for a given TextType
    pub fn from_text_type(text_type: TextType) -> Self {
        match text_type {
            TextType::Raw | TextType::Tip | TextType::System |
            TextType::Json | TextType::WhisperJson | TextType::AnnouncementJson => {
                TextFormatType::MessageOnly
            }
            TextType::Chat | TextType::Whisper | TextType::Announcement => {
                TextFormatType::AuthorAndMessage
            }
            TextType::Translation | TextType::Popup | TextType::JukeboxPopup => {
                TextFormatType::MessageAndParams
            }
        }
    }
}

/// Packet ID: 9
///
/// Used for sending and receiving chat messages between client and server.
///
/// ## Version History
/// - v291: Base format (type, needs_translation, content, xuid, platform_chat_id)
/// - v685: Added filtered_message field
/// - v898: Complete format restructure (needs_translation first, format type byte, format strings)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/TextPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 9, internal = true)]
#[serializer_override(since = 898, module = "text_v898")]
pub struct TextPacket {
    /// The type of text message (serialized as u8, the default for enums)
    #[wire(U8)]
    pub text_type: TextType,

    /// Whether the message needs translation
    pub needs_translation: bool,

    /// The name of the message source (for CHAT, WHISPER, ANNOUNCEMENT)
    pub source_name: String,

    /// The message content
    pub message: String,

    /// Translation parameters (for TRANSLATION, POPUP, JUKEBOX_POPUP)
    pub parameters: Vec<String>,

    /// Xbox User ID of the sender
    pub xuid: String,

    /// Platform-specific chat ID
    pub platform_chat_id: String,

    /// Filtered message content
    #[since(685)]
    pub filtered_message: String,
}

impl TextPacket {
    /// Create a new raw text message
    pub fn raw(message: impl Into<String>) -> Self {
        Self {
            text_type: TextType::Raw,
            message: message.into(),
            ..Default::default()
        }
    }

    /// Create a new chat message
    pub fn chat(source_name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            text_type: TextType::Chat,
            source_name: source_name.into(),
            message: message.into(),
            ..Default::default()
        }
    }

    /// Create a new system message
    pub fn system(message: impl Into<String>) -> Self {
        Self {
            text_type: TextType::System,
            message: message.into(),
            ..Default::default()
        }
    }

    /// Create a new tip message
    pub fn tip(message: impl Into<String>) -> Self {
        Self {
            text_type: TextType::Tip,
            message: message.into(),
            ..Default::default()
        }
    }

    /// Create a translation message
    pub fn translation(key: impl Into<String>, parameters: Vec<String>) -> Self {
        Self {
            text_type: TextType::Translation,
            needs_translation: true,
            message: key.into(),
            parameters,
            ..Default::default()
        }
    }
}

crate::wire::wire_id!(TextType: u8);

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use crate::packet::VersionedPacket;

    #[test]
    fn test_text_roundtrip_v291() {
        let original = TextPacket::chat("Player1", "Hello world!");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TextPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.text_type, TextType::Chat);
        assert_eq!(decoded.source_name, "Player1");
        assert_eq!(decoded.message, "Hello world!");
    }

    #[test]
    fn test_text_v685_adds_filtered_message() {
        let mut original = TextPacket::system("Test");
        original.filtered_message = "Filtered".to_string();

        // v685+ includes filtered_message
        let mut buf_v685 = BytesMut::new();
        original.serialize(&mut buf_v685, 685).unwrap();

        // v291 does not include filtered_message
        let mut buf_v291 = BytesMut::new();
        original.serialize(&mut buf_v291, 291).unwrap();

        assert!(buf_v685.len() > buf_v291.len());

        // Roundtrip v685
        let mut read_buf = buf_v685.freeze();
        let decoded = TextPacket::deserialize(&mut read_buf, 685).unwrap();
        assert_eq!(decoded.filtered_message, "Filtered");
    }

    #[test]
    fn test_text_tier3_routing_to_v898() {
        // This tests that the macro routes v898+ to text_v898 module
        let original = TextPacket::chat("Player1", "Hello!");

        // Serialize at v898 - should use completely different format
        let mut buf_v898 = BytesMut::new();
        original.serialize(&mut buf_v898, 898).unwrap();

        // Serialize at v897 - should use base format
        let mut buf_v897 = BytesMut::new();
        original.serialize(&mut buf_v897, 897).unwrap();

        // v898 format is different structure, verify they're different
        assert_ne!(buf_v898.as_ref(), buf_v897.as_ref());

        // Both should roundtrip correctly
        let mut read_v898 = buf_v898.freeze();
        let decoded_v898 = TextPacket::deserialize(&mut read_v898, 898).unwrap();
        assert_eq!(decoded_v898.message, "Hello!");

        let mut read_v897 = buf_v897.freeze();
        let decoded_v897 = TextPacket::deserialize(&mut read_v897, 897).unwrap();
        assert_eq!(decoded_v897.message, "Hello!");
    }

    #[test]
    fn test_text_with_parameters() {
        let original = TextPacket::translation("chat.type.text", vec![
            "Player1".to_string(),
            "Hello".to_string(),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TextPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.text_type, TextType::Translation);
        assert!(decoded.needs_translation);
        assert_eq!(decoded.parameters.len(), 2);
        assert_eq!(decoded.parameters[0], "Player1");
        assert_eq!(decoded.parameters[1], "Hello");
    }
}
