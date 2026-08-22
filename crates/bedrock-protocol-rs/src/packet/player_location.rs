//! Player location packet
//!
//! Sends player location information to another player.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerLocationPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerLocationPacket.java
//!
//! Serializers: v800
//!
//! Packet ID: 326

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Type of player location update
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PlayerLocationType {
    /// Show coordinates to the player
    #[default]
    Coordinates = 0,
    /// Hide the player location
    Hide = 1,
}

impl PlayerLocationType {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Coordinates),
            1 => Some(Self::Hide),
            _ => None,
        }
    }

    /// Get the ordinal value
    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Packet ID: 326
///
/// Sends player location information to another player.
/// Used for sharing coordinates between players.
///
/// ## Version History
/// - v800: First introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerLocationPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerLocationPacket {
    /// Type of location update
    pub location_type: PlayerLocationType,
    /// Target entity ID (the player whose location is being shared)
    pub target_entity_id: i64,
    /// Position (only present for Coordinates type)
    pub position: Vector3f,
}

impl PlayerLocationPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 326;

    /// Create a new coordinates location packet
    pub fn coordinates(target_entity_id: i64, position: Vector3f) -> Self {
        Self {
            location_type: PlayerLocationType::Coordinates,
            target_entity_id,
            position,
        }
    }

    /// Create a hide location packet
    pub fn hide(target_entity_id: i64) -> Self {
        Self {
            location_type: PlayerLocationType::Hide,
            target_entity_id,
            position: Vector3f::default(),
        }
    }
}

impl BedrockPacket for PlayerLocationPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerLocation
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerLocationPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            // v2168 reorders targetEntityId before the type, and writes the type ordinal
            // twice - once as an unsigned VarInt, once (redundantly) as a signed VarInt.
            buf.write_var_long(self.target_entity_id);
            buf.write_unsigned_var_int(self.location_type.ordinal() as u32);
            buf.write_var_int(self.location_type.ordinal());
        } else {
            // Type as little-endian i32
            buf.put_i32_le(self.location_type.ordinal());

            // Target entity ID as VarLong
            buf.write_var_long(self.target_entity_id);
        }

        // Position only for Coordinates type
        if self.location_type == PlayerLocationType::Coordinates {
            buf.write_float_le(self.position.x);
            buf.write_float_le(self.position.y);
            buf.write_float_le(self.position.z);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (target_entity_id, location_type) = if version >= 2168 {
            let target_entity_id = buf.read_var_long()?;
            let type_ordinal = buf.read_unsigned_var_int()? as i32;
            let _duplicate_type_ordinal = buf.read_var_int()?;
            let location_type = PlayerLocationType::from_ordinal(type_ordinal)
                .ok_or(ProtocolError::InvalidEnumValue(type_ordinal))?;
            (target_entity_id, location_type)
        } else {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let type_ordinal = buf.get_i32_le();
            let location_type = PlayerLocationType::from_ordinal(type_ordinal)
                .ok_or(ProtocolError::InvalidEnumValue(type_ordinal))?;
            let target_entity_id = buf.read_var_long()?;
            (target_entity_id, location_type)
        };

        // Position only for Coordinates type
        let position = if location_type == PlayerLocationType::Coordinates {
            let x = buf.read_float_le()?;
            let y = buf.read_float_le()?;
            let z = buf.read_float_le()?;
            Vector3f { x, y, z }
        } else {
            Vector3f::default()
        };

        Ok(Self {
            location_type,
            target_entity_id,
            position,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_coordinates() {
        let packet = PlayerLocationPacket::coordinates(
            12345,
            Vector3f::new(100.5, 64.0, -200.25),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerLocationPacket::deserialize(&mut read_buf, 800).unwrap();

        assert_eq!(decoded.location_type, PlayerLocationType::Coordinates);
        assert_eq!(decoded.target_entity_id, 12345);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
    }

    #[test]
    fn test_roundtrip_hide() {
        let packet = PlayerLocationPacket::hide(67890);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerLocationPacket::deserialize(&mut read_buf, 800).unwrap();

        assert_eq!(decoded.location_type, PlayerLocationType::Hide);
        assert_eq!(decoded.target_entity_id, 67890);
    }

    #[test]
    fn test_roundtrip_v2168_coordinates() {
        let packet = PlayerLocationPacket::coordinates(
            12345,
            Vector3f::new(100.5, 64.0, -200.25),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerLocationPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.location_type, PlayerLocationType::Coordinates);
        assert_eq!(decoded.target_entity_id, 12345);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
    }

    #[test]
    fn test_roundtrip_v2168_hide() {
        let packet = PlayerLocationPacket::hide(67890);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerLocationPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.location_type, PlayerLocationType::Hide);
        assert_eq!(decoded.target_entity_id, 67890);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerLocationPacket::PACKET_ID, 326);
        assert_eq!(PlayerLocationPacket::packet_id(), 326);
    }
}
