//! Anvil damage packet.
//!
//! Sent by the client when it breaks an anvil by dropping it far enough to damage it.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AnvilDamagePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AnvilDamagePacket.java
//!
//! Packet ID: 141

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, Vector3i};

/// Packet ID: 141
///
/// `damage` is deprecated since v2168 and no longer present on the wire from that version on.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AnvilDamagePacket.java
#[derive(Debug, Clone, Default)]
pub struct AnvilDamagePacket {
    /// The anvil's remaining damage, deprecated and removed from the wire at v2168+.
    pub damage: i8,
    /// The anvil's block position.
    pub position: Vector3i,
}

impl AnvilDamagePacket {
    pub const PACKET_ID: u32 = 141;
}

impl BedrockPacket for AnvilDamagePacket {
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

impl VersionedPacket for AnvilDamagePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version < 2168 {
            buf.put_i8(self.damage);
        }
        self.position.serialize_block_position(buf, version);
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let damage = if version < 2168 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i8()
        } else {
            0
        };
        let position = Vector3i::deserialize_block_position(buf, version)?;
        Ok(Self { damage, position })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anvil_damage_roundtrip_v388() {
        let original = AnvilDamagePacket {
            damage: 5,
            position: Vector3i { x: 10, y: 64, z: -20 },
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnvilDamagePacket::deserialize(&mut read_buf, 388).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.damage, 5);
        assert_eq!(decoded.position, original.position);
    }

    #[test]
    fn test_anvil_damage_roundtrip_v2168_drops_damage_field() {
        let original = AnvilDamagePacket {
            damage: 5,
            position: Vector3i { x: 10, y: 64, z: -20 },
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnvilDamagePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        // damage is no longer on the wire at v2168+, so it always decodes to the default.
        assert_eq!(decoded.damage, 0);
        assert_eq!(decoded.position, original.position);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AnvilDamagePacket::packet_id(), 141);
        assert_eq!(AnvilDamagePacket::PACKET_ID, 141);
    }
}
