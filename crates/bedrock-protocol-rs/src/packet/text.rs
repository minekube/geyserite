//! A chat message, tip, popup or announcement
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TextPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TextPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{read_optional, write_optional, Codec, Wire, U8};

crate::wire::wire_enum! {
    pub enum TextType {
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
        AnnouncementJson = 11,
    }
}

const MESSAGE_ONLY: u8 = 0;
const AUTHOR_AND_MESSAGE: u8 = 1;
const MESSAGE_AND_PARAMS: u8 = 2;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextPacket {
    pub text_type: TextType,
    pub needs_translation: bool,
    /// For chat messages, whispers and announcements
    pub source_name: String,
    pub message: String,
    /// For translations and popups
    pub parameters: Vec<String>,
    /// For translations and popups, since version 2259
    pub queue: bool,
    pub xuid: String,
    pub platform_chat_id: String,
    /// Empty when nothing was filtered
    pub filtered_message: String,
}

impl TextPacket {
    pub fn system(message: impl Into<String>) -> Self {
        Self { text_type: TextType::System, message: message.into(), ..Default::default() }
    }

    fn category(&self) -> u8 {
        use TextType::*;
        match self.text_type {
            Raw | Tip | System | Json | WhisperJson | AnnouncementJson => MESSAGE_ONLY,
            Chat | Whisper | Announcement => AUTHOR_AND_MESSAGE,
            Translation | Popup | JukeboxPopup => MESSAGE_AND_PARAMS,
        }
    }
}

impl VersionedPacket for TextPacket {
    fn packet_id() -> u32 {
        9
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let category = self.category();
        buf.write_bool(self.needs_translation);
        category.write(buf, version)?;
        U8::write(&self.text_type, buf, version)?;
        if category == AUTHOR_AND_MESSAGE {
            buf.write_string(&self.source_name);
        }
        // The client does not take an empty message
        buf.write_string(if self.message.is_empty() { " " } else { &self.message });
        if category == MESSAGE_AND_PARAMS {
            self.parameters.write(buf, version)?;
            if version >= 2259 {
                buf.write_bool(self.queue);
            }
        }
        buf.write_string(&self.xuid);
        buf.write_string(&self.platform_chat_id);
        let filtered = Some(&self.filtered_message).filter(|message| !message.is_empty());
        write_optional(buf, filtered, |buf, message| message.write(buf, version))
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let needs_translation = buf.read_bool()?;
        let category = u8::read(buf, version)?;
        if category > MESSAGE_AND_PARAMS {
            return Err(ProtocolError::InvalidEnumValue(category.into()));
        }
        let mut packet = Self { needs_translation, text_type: U8::read(buf, version)?, ..Default::default() };
        if category == AUTHOR_AND_MESSAGE {
            packet.source_name = buf.read_string()?;
        }
        packet.message = buf.read_string()?;
        if category == MESSAGE_AND_PARAMS {
            packet.parameters = Wire::read(buf, version)?;
            packet.queue = version >= 2259 && buf.read_bool()?;
        }
        packet.xuid = buf.read_string()?;
        packet.platform_chat_id = buf.read_string()?;
        packet.filtered_message = read_optional(buf, VarIntRead::read_string)?.unwrap_or_default();
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(packet: &TextPacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&TextPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn a_translation_has_an_unsigned_number_of_parameters() {
        let packet = TextPacket {
            text_type: TextType::Translation,
            needs_translation: true,
            message: "%k".into(),
            parameters: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        assert_eq!(bytes(&packet, 2169), [1, 2, 2, 2, b'%', b'k', 2, 1, b'a', 1, b'b', 0, 0, 0]);
        // `queue` stands behind the parameters since 2259
        assert_eq!(bytes(&packet, 2259), [1, 2, 2, 2, b'%', b'k', 2, 1, b'a', 1, b'b', 0, 0, 0, 0]);
    }

    #[test]
    fn a_chat_message_has_its_author_and_an_optional_filtered_message() {
        let mut packet = TextPacket {
            text_type: TextType::Chat,
            source_name: "S".into(),
            message: "hi".into(),
            xuid: "7".into(),
            ..Default::default()
        };
        assert_eq!(bytes(&packet, 2169), [0, 1, 1, 1, b'S', 2, b'h', b'i', 1, b'7', 0, 0]);
        packet.filtered_message = "**".into();
        assert_eq!(bytes(&packet, 2169), [0, 1, 1, 1, b'S', 2, b'h', b'i', 1, b'7', 0, 1, 2, b'*', b'*']);
    }

    #[test]
    fn an_empty_message_is_a_space() {
        let mut buf = BytesMut::new();
        TextPacket::system("").serialize(&mut buf, 924).unwrap();
        assert_eq!(&buf[..], [0, 0, 6, 1, b' ', 0, 0, 0]);
    }

    #[test]
    fn malformed_messages_are_errors() {
        for bytes in [&[][..], &[0], &[0, 3, 0], &[0, 0, 12, 0, 0, 0, 0], &[0, 2, 2, 0, 0xff, 0xff, 0xff, 0xff, 0xf]] {
            assert!(TextPacket::deserialize(&mut Bytes::copy_from_slice(bytes), 2169).is_err(), "{bytes:?}");
        }
    }
}
