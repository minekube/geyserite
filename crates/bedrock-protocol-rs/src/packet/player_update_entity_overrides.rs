//! Player update entity overrides packet.
//!
//! Sent by the server to override an entity property for one player only (e.g. a client-side
//! visual property tweak that shouldn't affect how other players see the entity).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerUpdateEntityOverridesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerUpdateEntityOverridesPacket.java
//!
//! Packet ID: 325 (since v786)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// The kind of entity-property override being applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PlayerUpdateEntityOverrideType {
    #[default]
    ClearOverrides = 0,
    RemoveOverride = 1,
    SetIntOverride = 2,
    SetFloatOverride = 3,
}

impl PlayerUpdateEntityOverrideType {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::ClearOverrides),
            1 => Some(Self::RemoveOverride),
            2 => Some(Self::SetIntOverride),
            3 => Some(Self::SetFloatOverride),
            _ => None,
        }
    }

    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Packet ID: 325
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerUpdateEntityOverridesPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerUpdateEntityOverridesPacket {
    pub entity_unique_id: i64,
    pub property_index: i32,
    pub update_type: PlayerUpdateEntityOverrideType,
    /// Only meaningful when `update_type` is `SetIntOverride`.
    pub int_value: i32,
    /// Only meaningful when `update_type` is `SetFloatOverride`.
    pub float_value: f32,
}

impl PlayerUpdateEntityOverridesPacket {
    pub const PACKET_ID: u32 = 325;
}

impl BedrockPacket for PlayerUpdateEntityOverridesPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerUpdateEntityOverridesPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_long(self.entity_unique_id);
        buf.write_unsigned_var_int(self.property_index as u32);

        // v2168 adds a redundant duplicate encoding of the update type: an unsigned VarInt
        // ordinal (new) followed by the same ordinal as a raw byte (the pre-2168 encoding).
        if version >= 2168 {
            buf.write_unsigned_var_int(self.update_type.ordinal() as u32);
        }
        buf.put_u8(self.update_type.ordinal() as u8);

        match self.update_type {
            PlayerUpdateEntityOverrideType::SetIntOverride => buf.put_i32_le(self.int_value),
            PlayerUpdateEntityOverrideType::SetFloatOverride => buf.put_f32_le(self.float_value),
            _ => {}
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let entity_unique_id = buf.read_var_long()?;
        let property_index = buf.read_unsigned_var_int()? as i32;

        let type_ordinal = if version >= 2168 {
            let ordinal = buf.read_unsigned_var_int()? as i32;
            let legacy_ordinal = buf.read_u8()? as i32;
            if ordinal != legacy_ordinal {
                return Err(ProtocolError::DeserializeError(
                    "PlayerUpdateEntityOverridesPacket update type mismatch between VarInt and legacy byte encoding".to_string(),
                ));
            }
            ordinal
        } else {
            buf.read_u8()? as i32
        };
        let update_type = PlayerUpdateEntityOverrideType::from_ordinal(type_ordinal)
            .ok_or(ProtocolError::InvalidEnumValue(type_ordinal))?;

        let (int_value, float_value) = match update_type {
            PlayerUpdateEntityOverrideType::SetIntOverride => (buf.get_i32_le(), 0.0),
            PlayerUpdateEntityOverrideType::SetFloatOverride => (0, buf.get_f32_le()),
            _ => (0, 0.0),
        };

        Ok(Self {
            entity_unique_id,
            property_index,
            update_type,
            int_value,
            float_value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v786_set_int_override() {
        let original = PlayerUpdateEntityOverridesPacket {
            entity_unique_id: 12345,
            property_index: 3,
            update_type: PlayerUpdateEntityOverrideType::SetIntOverride,
            int_value: 42,
            float_value: 0.0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerUpdateEntityOverridesPacket::deserialize(&mut read_buf, 786).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.entity_unique_id, 12345);
        assert_eq!(decoded.property_index, 3);
        assert_eq!(decoded.update_type, PlayerUpdateEntityOverrideType::SetIntOverride);
        assert_eq!(decoded.int_value, 42);
    }

    #[test]
    fn test_roundtrip_v786_clear_overrides() {
        let original = PlayerUpdateEntityOverridesPacket {
            entity_unique_id: 999,
            property_index: 0,
            update_type: PlayerUpdateEntityOverrideType::ClearOverrides,
            int_value: 0,
            float_value: 0.0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerUpdateEntityOverridesPacket::deserialize(&mut read_buf, 786).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.update_type, PlayerUpdateEntityOverrideType::ClearOverrides);
    }

    #[test]
    fn test_roundtrip_v2168_set_float_override_with_duplicate_type_encoding() {
        let original = PlayerUpdateEntityOverridesPacket {
            entity_unique_id: 555,
            property_index: 7,
            update_type: PlayerUpdateEntityOverrideType::SetFloatOverride,
            int_value: 0,
            float_value: 1.5,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        // The redundant VarInt duplicate adds exactly one byte for a low ordinal value
        // versus the pre-2168 wire form.
        let mut pre_v2168 = BytesMut::new();
        original.serialize(&mut pre_v2168, 786).unwrap();
        assert_eq!(buf.len(), pre_v2168.len() + 1);

        let mut read_buf = buf.freeze();
        let decoded = PlayerUpdateEntityOverridesPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.entity_unique_id, 555);
        assert_eq!(decoded.property_index, 7);
        assert_eq!(decoded.update_type, PlayerUpdateEntityOverrideType::SetFloatOverride);
        assert_eq!(decoded.float_value, 1.5);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerUpdateEntityOverridesPacket::packet_id(), 325);
        assert_eq!(PlayerUpdateEntityOverridesPacket::PACKET_ID, 325);
    }
}
