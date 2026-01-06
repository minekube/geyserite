//! Emote packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EmotePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EmotePacket.java
//!
//! Packet ID: 138
//!
//! Tier 2 packet: Field ordering changes between versions.
//! - v388: runtimeEntityId, emoteId, flags
//! - v589: runtimeEntityId, emoteId, xuid, platformId, flags
//! - v729: runtimeEntityId, emoteId, emoteDuration, xuid, platformId, flags

use bytes::{Bytes, BytesMut};
use std::collections::HashSet;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Emote flags
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/EmoteFlag.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EmoteFlag {
    /// The emote was triggered server-side
    ServerSide = 0,
    /// Mute emote chat message (since v567)
    MuteEmoteChat = 1,
}

impl EmoteFlag {
    /// Convert flag to bit position
    pub fn bit(&self) -> u8 {
        1 << (*self as u8)
    }
}

/// Packet ID: 138
///
/// Sent when a player performs an emote animation.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/EmotePacket.java
#[derive(Debug, Clone, Default)]
pub struct EmotePacket {
    /// The runtime entity ID of the entity performing the emote
    pub runtime_entity_id: u64,

    /// The UUID of the emote animation
    pub emote_id: String,

    /// Xbox User ID (since v589)
    pub xuid: String,

    /// Platform-specific online ID (since v589)
    pub platform_id: String,

    /// Emote flags
    pub flags: HashSet<EmoteFlag>,

    /// Duration of the emote in ticks (since v729)
    pub emote_duration: u32,
}

impl EmotePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 138;

    /// Create a new EmotePacket
    pub fn new(runtime_entity_id: u64, emote_id: impl Into<String>) -> Self {
        Self {
            runtime_entity_id,
            emote_id: emote_id.into(),
            xuid: String::new(),
            platform_id: String::new(),
            flags: HashSet::new(),
            emote_duration: 0,
        }
    }

    /// Create a server-side emote packet
    pub fn server_side(runtime_entity_id: u64, emote_id: impl Into<String>) -> Self {
        let mut flags = HashSet::new();
        flags.insert(EmoteFlag::ServerSide);
        Self {
            runtime_entity_id,
            emote_id: emote_id.into(),
            xuid: String::new(),
            platform_id: String::new(),
            flags,
            emote_duration: 0,
        }
    }

    fn flags_to_byte(&self) -> u8 {
        let mut bits: u8 = 0;
        for flag in &self.flags {
            bits |= flag.bit();
        }
        bits
    }

    fn flags_from_byte(byte: u8) -> HashSet<EmoteFlag> {
        let mut flags = HashSet::new();
        if byte & EmoteFlag::ServerSide.bit() != 0 {
            flags.insert(EmoteFlag::ServerSide);
        }
        if byte & EmoteFlag::MuteEmoteChat.bit() != 0 {
            flags.insert(EmoteFlag::MuteEmoteChat);
        }
        flags
    }
}

impl BedrockPacket for EmotePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Emote
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for EmotePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // All versions: runtime entity ID
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // All versions: emote ID
        buf.write_string(&self.emote_id);

        // v729+: emote duration comes before xuid/platformId
        if version >= 729 {
            buf.write_unsigned_var_int(self.emote_duration);
        }

        // v589+: xuid and platform ID
        if version >= 589 {
            buf.write_string(&self.xuid);
            buf.write_string(&self.platform_id);
        }

        // All versions: flags (single byte)
        buf.write_bool(false); // Write as u8
        let flags_byte = self.flags_to_byte();
        // Overwrite the last byte with actual flags
        let len = buf.len();
        buf[len - 1] = flags_byte;

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // All versions: runtime entity ID
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // All versions: emote ID
        let emote_id = buf.read_string()?;

        // v729+: emote duration
        let emote_duration = if version >= 729 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        // v589+: xuid and platform ID
        let (xuid, platform_id) = if version >= 589 {
            (buf.read_string()?, buf.read_string()?)
        } else {
            (String::new(), String::new())
        };

        // All versions: flags (single byte)
        let flags_byte = buf.read_u8()?;
        let flags = Self::flags_from_byte(flags_byte);

        Ok(Self {
            runtime_entity_id,
            emote_id,
            xuid,
            platform_id,
            flags,
            emote_duration,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v388() {
        let mut original = EmotePacket::new(12345, "emote_uuid_here");
        original.flags.insert(EmoteFlag::ServerSide);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmotePacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.emote_id, "emote_uuid_here");
        assert!(decoded.flags.contains(&EmoteFlag::ServerSide));
        // xuid/platformId not present in v388
        assert!(decoded.xuid.is_empty());
    }

    #[test]
    fn test_roundtrip_v589() {
        let mut original = EmotePacket::new(12345, "emote_uuid_here");
        original.xuid = "xuid123".to_string();
        original.platform_id = "platform456".to_string();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 589).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmotePacket::deserialize(&mut read_buf, 589).unwrap();

        assert_eq!(decoded.xuid, "xuid123");
        assert_eq!(decoded.platform_id, "platform456");
    }

    #[test]
    fn test_roundtrip_v729() {
        let mut original = EmotePacket::new(12345, "emote_uuid_here");
        original.xuid = "xuid123".to_string();
        original.platform_id = "platform456".to_string();
        original.emote_duration = 100;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmotePacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.emote_duration, 100);
        assert_eq!(decoded.xuid, "xuid123");
    }
}
