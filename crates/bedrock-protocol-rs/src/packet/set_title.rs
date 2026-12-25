//! SetTitle packet for title/subtitle display
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetTitlePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetTitlePacket.java

use bedrock_protocol_macros::BedrockPacket;

/// Title display types
///
/// Ported from: SetTitlePacket.Type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TitleType {
    /// Clear the current title
    #[default]
    Clear = 0,
    /// Reset title settings to defaults
    Reset = 1,
    /// Display a title
    Title = 2,
    /// Display a subtitle
    Subtitle = 3,
    /// Display an action bar message
    Actionbar = 4,
    /// Set fade in/stay/fade out times
    Times = 5,
    /// Display a title using JSON
    TitleJson = 6,
    /// Display a subtitle using JSON
    SubtitleJson = 7,
    /// Display an action bar using JSON
    ActionbarJson = 8,
}

impl TryFrom<i32> for TitleType {
    type Error = crate::types::ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(TitleType::Clear),
            1 => Ok(TitleType::Reset),
            2 => Ok(TitleType::Title),
            3 => Ok(TitleType::Subtitle),
            4 => Ok(TitleType::Actionbar),
            5 => Ok(TitleType::Times),
            6 => Ok(TitleType::TitleJson),
            7 => Ok(TitleType::SubtitleJson),
            8 => Ok(TitleType::ActionbarJson),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 88
///
/// Used to display titles, subtitles, and action bar messages on the client.
///
/// ## Version History
/// - v291: Base format (type, text, fade_in_time, stay_time, fade_out_time)
/// - v448: Added xuid and platform_online_id fields
/// - v712: Added filtered_title_text field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetTitlePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 88, internal = true)]
pub struct SetTitlePacket {
    /// The type of title operation (serialized as VarInt)
    #[wire(VarInt)]
    pub title_type: TitleType,

    /// The text to display
    pub text: String,

    /// Fade in time in ticks (1/20 second)
    pub fade_in_time: i32,

    /// Stay time in ticks
    pub stay_time: i32,

    /// Fade out time in ticks
    pub fade_out_time: i32,

    /// Xbox User ID
    #[since(448)]
    pub xuid: String,

    /// Platform-specific online ID
    #[since(448)]
    pub platform_online_id: String,

    /// Filtered title text
    #[since(712)]
    pub filtered_title_text: String,
}

impl SetTitlePacket {
    /// Create a packet to display a title
    pub fn title(text: impl Into<String>) -> Self {
        Self {
            title_type: TitleType::Title,
            text: text.into(),
            ..Default::default()
        }
    }

    /// Create a packet to display a subtitle
    pub fn subtitle(text: impl Into<String>) -> Self {
        Self {
            title_type: TitleType::Subtitle,
            text: text.into(),
            ..Default::default()
        }
    }

    /// Create a packet to display an action bar message
    pub fn actionbar(text: impl Into<String>) -> Self {
        Self {
            title_type: TitleType::Actionbar,
            text: text.into(),
            ..Default::default()
        }
    }

    /// Create a packet to set title animation times
    pub fn times(fade_in: i32, stay: i32, fade_out: i32) -> Self {
        Self {
            title_type: TitleType::Times,
            fade_in_time: fade_in,
            stay_time: stay,
            fade_out_time: fade_out,
            ..Default::default()
        }
    }

    /// Create a packet to clear the current title
    pub fn clear() -> Self {
        Self {
            title_type: TitleType::Clear,
            ..Default::default()
        }
    }

    /// Create a packet to reset title settings
    pub fn reset() -> Self {
        Self {
            title_type: TitleType::Reset,
            ..Default::default()
        }
    }

    /// Set the animation times
    pub fn with_times(mut self, fade_in: i32, stay: i32, fade_out: i32) -> Self {
        self.fade_in_time = fade_in;
        self.stay_time = stay;
        self.fade_out_time = fade_out;
        self
    }
}

crate::wire::wire_id!(TitleType: i32);

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use crate::packet::VersionedPacket;

    #[test]
    fn test_title_roundtrip_v291() {
        let original = SetTitlePacket::title("Welcome!");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetTitlePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.title_type, TitleType::Title);
        assert_eq!(decoded.text, "Welcome!");
    }

    #[test]
    fn test_times_roundtrip_v291() {
        let original = SetTitlePacket::times(10, 70, 20);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetTitlePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.title_type, TitleType::Times);
        assert_eq!(decoded.fade_in_time, 10);
        assert_eq!(decoded.stay_time, 70);
        assert_eq!(decoded.fade_out_time, 20);
    }

    #[test]
    fn test_v448_adds_xuid_fields() {
        let mut original = SetTitlePacket::title("Test");
        original.xuid = "12345".to_string();
        original.platform_online_id = "platform123".to_string();

        // v448+ should include xuid fields
        let mut buf_v448 = BytesMut::new();
        original.serialize(&mut buf_v448, 448).unwrap();

        // v291 should not include xuid fields
        let mut buf_v291 = BytesMut::new();
        original.serialize(&mut buf_v291, 291).unwrap();

        assert!(buf_v448.len() > buf_v291.len());

        // Roundtrip v448
        let mut read_buf = buf_v448.freeze();
        let decoded = SetTitlePacket::deserialize(&mut read_buf, 448).unwrap();
        assert_eq!(decoded.xuid, "12345");
        assert_eq!(decoded.platform_online_id, "platform123");
    }

    #[test]
    fn test_v712_adds_filtered_text() {
        let mut original = SetTitlePacket::title("Test");
        original.xuid = "12345".to_string();
        original.platform_online_id = "platform123".to_string();
        original.filtered_title_text = "Filtered".to_string();

        // v712+ should include filtered_title_text
        let mut buf_v712 = BytesMut::new();
        original.serialize(&mut buf_v712, 712).unwrap();

        // v448 should not include filtered_title_text
        let mut buf_v448 = BytesMut::new();
        original.serialize(&mut buf_v448, 448).unwrap();

        assert!(buf_v712.len() > buf_v448.len());

        // Roundtrip v712
        let mut read_buf = buf_v712.freeze();
        let decoded = SetTitlePacket::deserialize(&mut read_buf, 712).unwrap();
        assert_eq!(decoded.filtered_title_text, "Filtered");
    }
}
