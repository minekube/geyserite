//! TextPacket v898 serializer override (Tier 3)
//!
//! This module provides a complete serialization override for TextPacket in v898+.
//! The wire format was completely restructured in this version:
//!
//! ## v291-v897 Format:
//! 1. text_type (u8)
//! 2. needs_translation (bool)
//! 3. [type-dependent content: source_name, message, parameters]
//! 4. xuid (string)
//! 5. platform_chat_id (string)
//! 6. filtered_message (string, v685+)
//!
//! ## v898+ Format:
//! 1. needs_translation (bool) - MOVED TO FRONT
//! 2. format_type (u8: 0=MessageOnly, 1=AuthorAndMessage, 2=MessageAndParams)
//! 3. format_strings (varies by format_type)
//! 4. text_type (u8) - NOW AFTER FORMAT
//! 5. [type-dependent content]
//! 6. xuid (string)
//! 7. platform_chat_id (string)
//! 8. filtered_message (optional string)
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/TextSerializer_v898.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v898/serializer/TextSerializer_v898.java

use super::text::{TextFormatType, TextPacket, TextType};
use crate::types::{ProtocolError, ReadExt, VarIntRead, VarIntWrite};
use bytes::{Buf, BufMut, Bytes, BytesMut};

/// Format strings for MessageOnly format (6 strings)
const MESSAGE_ONLY_FORMAT_STRINGS: [&str; 6] = [
    "raw",
    "tip",
    "systemMessage",
    "textObjectWhisper",
    "textObjectAnnouncement",
    "textObject",
];

/// Format strings for AuthorAndMessage format (3 strings)
const AUTHOR_AND_MESSAGE_FORMAT_STRINGS: [&str; 3] = ["chat", "whisper", "announcement"];

/// Format strings for MessageAndParams format (3 strings)
const MESSAGE_AND_PARAMS_FORMAT_STRINGS: [&str; 3] = ["translate", "popup", "jukeboxPopup"];

/// Serialize TextPacket using v898+ format
pub fn serialize(
    buf: &mut BytesMut,
    packet: &TextPacket,
    version: i32,
) -> Result<(), ProtocolError> {
    let text_type = packet.text_type;
    let format_type = TextFormatType::from_text_type(text_type);

    // 1. needs_translation (moved to front in v898)
    buf.put_u8(if packet.needs_translation { 1 } else { 0 });

    // 2. format_type
    buf.put_u8(format_type as u8);

    // 3. format_strings (v898-v923 only — v924+ removes these)
    if version < 924 {
        match format_type {
            TextFormatType::MessageOnly => {
                for s in MESSAGE_ONLY_FORMAT_STRINGS.iter() {
                    buf.write_string(s);
                }
            }
            TextFormatType::AuthorAndMessage => {
                for s in AUTHOR_AND_MESSAGE_FORMAT_STRINGS.iter() {
                    buf.write_string(s);
                }
            }
            TextFormatType::MessageAndParams => {
                for s in MESSAGE_AND_PARAMS_FORMAT_STRINGS.iter() {
                    buf.write_string(s);
                }
            }
        }
    }

    // 4. text_type (after format in v898, after format_type in v924)
    buf.put_u8(text_type as u8);

    // 5. type-dependent content
    match format_type {
        TextFormatType::MessageOnly => {
            // Just the message (ensure non-empty)
            let message = if packet.message.is_empty() {
                " "
            } else {
                &packet.message
            };
            buf.write_string(message);
        }
        TextFormatType::AuthorAndMessage => {
            // source_name + message
            buf.write_string(&packet.source_name);
            let message = if packet.message.is_empty() {
                " "
            } else {
                &packet.message
            };
            buf.write_string(message);
        }
        TextFormatType::MessageAndParams => {
            // message + parameters array
            let message = if packet.message.is_empty() {
                " "
            } else {
                &packet.message
            };
            buf.write_string(message);
            // Write parameters as array
            buf.write_var_int(packet.parameters.len() as i32);
            for param in &packet.parameters {
                buf.write_string(param);
            }
        }
    }

    // 6. xuid
    buf.write_string(&packet.xuid);

    // 7. platform_chat_id
    buf.write_string(&packet.platform_chat_id);

    // 8. filtered_message
    if version >= 924 {
        // v924+: always write filtered as a plain string
        buf.write_string(&packet.filtered_message);
    } else {
        // v898-v923: optional presence bool then string
        if packet.filtered_message.is_empty() {
            buf.put_u8(0); // Not present
        } else {
            buf.put_u8(1); // Present
            buf.write_string(&packet.filtered_message);
        }
    }

    Ok(())
}

/// Deserialize TextPacket using v898+ format
pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<TextPacket, ProtocolError> {
    let mut packet = TextPacket::default();

    // 1. needs_translation (moved to front in v898)
    packet.needs_translation = buf.get_u8() != 0;

    // 2. format_type
    let format_type_byte = buf.get_u8();

    // 3. Skip format strings (v898-v923 only — v924+ doesn't have them)
    if version < 924 {
        let skip_count = match format_type_byte {
            0 => 6, // MessageOnly
            1 => 3, // AuthorAndMessage
            2 => 3, // MessageAndParams
            _ => return Err(ProtocolError::InvalidEnumValue(format_type_byte as i32)),
        };
        for _ in 0..skip_count {
            let _ignored = buf.read_string()?;
        }
    }

    // 4. text_type
    let text_type_byte = buf.get_u8();
    packet.text_type = TextType::try_from(text_type_byte)?;

    // 5. type-dependent content
    match format_type_byte {
        0 => {
            // MessageOnly: just the message
            packet.message = buf.read_string()?;
        }
        1 => {
            // AuthorAndMessage: source_name + message
            packet.source_name = buf.read_string()?;
            packet.message = buf.read_string()?;
        }
        2 => {
            // MessageAndParams: message + parameters array
            packet.message = buf.read_string()?;
            let param_count = buf.read_var_i32()? as usize;
            packet.parameters = Vec::with_capacity(param_count);
            for _ in 0..param_count {
                packet.parameters.push(buf.read_string()?);
            }
        }
        _ => return Err(ProtocolError::InvalidEnumValue(format_type_byte as i32)),
    }

    // 6. xuid
    packet.xuid = buf.read_string()?;

    // 7. platform_chat_id
    packet.platform_chat_id = buf.read_string()?;

    // 8. filtered_message
    if version >= 924 {
        // v924+: always read as a plain string
        packet.filtered_message = buf.read_string()?;
    } else {
        // v898-v923: optional presence bool then string
        let has_filtered = buf.get_u8() != 0;
        if has_filtered {
            packet.filtered_message = buf.read_string()?;
        }
    }

    Ok(packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v898_roundtrip_raw() {
        let packet = TextPacket {
            text_type: TextType::Raw,
            needs_translation: false,
            message: "Hello world!".to_string(),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        serialize(&mut buf, &packet, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(packet.text_type, decoded.text_type);
        assert_eq!(packet.needs_translation, decoded.needs_translation);
        assert_eq!(packet.message, decoded.message);
    }

    #[test]
    fn test_v898_roundtrip_chat() {
        let packet = TextPacket {
            text_type: TextType::Chat,
            needs_translation: false,
            source_name: "Player1".to_string(),
            message: "Hey everyone!".to_string(),
            xuid: "12345".to_string(),
            platform_chat_id: "abc".to_string(),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        serialize(&mut buf, &packet, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(packet.text_type, decoded.text_type);
        assert_eq!(packet.source_name, decoded.source_name);
        assert_eq!(packet.message, decoded.message);
        assert_eq!(packet.xuid, decoded.xuid);
    }

    #[test]
    fn test_v898_roundtrip_translation() {
        let packet = TextPacket {
            text_type: TextType::Translation,
            needs_translation: true,
            message: "item.apple".to_string(),
            parameters: vec!["arg1".to_string(), "arg2".to_string()],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        serialize(&mut buf, &packet, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(packet.text_type, decoded.text_type);
        assert_eq!(packet.needs_translation, decoded.needs_translation);
        assert_eq!(packet.message, decoded.message);
        assert_eq!(packet.parameters, decoded.parameters);
    }

    #[test]
    fn test_v898_filtered_message() {
        let packet = TextPacket {
            text_type: TextType::System,
            message: "Important message".to_string(),
            filtered_message: "filtered content".to_string(),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        serialize(&mut buf, &packet, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(packet.filtered_message, decoded.filtered_message);
    }
}
