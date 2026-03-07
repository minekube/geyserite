//! Add painting packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddPaintingPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddPaintingPacket.java
//!
//! Packet ID: 22
//!
//! Spawns a painting entity in the world.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::types::Vector3f;
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 22
///
/// Spawns a painting entity in the world.
///
/// ## Version History
/// - v291: Position written as BlockPosition (VarInt x, VarInt y, VarInt z)
/// - v361+: Position written as Vector3f (3 floats LE)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AddPaintingPacket.java
#[derive(Debug, Clone, Default)]
pub struct AddPaintingPacket {
    /// Unique entity ID (signed VarLong)
    pub unique_entity_id: i64,
    /// Runtime entity ID (unsigned VarLong)
    pub runtime_entity_id: u64,
    /// Position in the world
    pub position: Vector3f,
    /// Direction the painting faces (0=south, 1=west, 2=north, 3=east)
    pub direction: i32,
    /// The painting motive/type (e.g., "Kebab", "Aztec", "Alban", etc.)
    pub motive: String,
}

impl AddPaintingPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 22;

    /// Create a new AddPaintingPacket
    pub fn new(
        unique_entity_id: i64,
        runtime_entity_id: u64,
        position: Vector3f,
        direction: i32,
        motive: impl Into<String>,
    ) -> Self {
        Self {
            unique_entity_id,
            runtime_entity_id,
            position,
            direction,
            motive: motive.into(),
        }
    }
}

impl VersionedPacket for AddPaintingPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_long(self.unique_entity_id);
        buf.write_unsigned_var_long(self.runtime_entity_id);

        if version >= 361 {
            // v361+: Write as Vector3f (3 floats LE)
            buf.put_f32_le(self.position.x);
            buf.put_f32_le(self.position.y);
            buf.put_f32_le(self.position.z);
        } else {
            // v291-v360: Write as BlockPosition (x,z signed VarInt, y unsigned VarInt)
            // Matches CloudburstMC helper.writeBlockPosition()
            buf.write_var_int(self.position.x as i32);
            buf.write_unsigned_var_int(self.position.y as u32);
            buf.write_var_int(self.position.z as i32);
        }

        buf.write_var_int(self.direction);
        buf.write_string(&self.motive);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let unique_entity_id = buf.read_var_long()?;
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        let position = if version >= 361 {
            // v361+: Read as Vector3f (3 floats LE)
            if buf.remaining() < 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Vector3f {
                x: buf.get_f32_le(),
                y: buf.get_f32_le(),
                z: buf.get_f32_le(),
            }
        } else {
            // v291-v360: Read as BlockPosition (x,z signed VarInt, y unsigned VarInt)
            // Matches CloudburstMC helper.readBlockPosition()
            Vector3f {
                x: buf.read_var_int()? as f32,
                y: buf.read_unsigned_var_int()? as f32,
                z: buf.read_var_int()? as f32,
            }
        };

        let direction = buf.read_var_int()?;
        let motive = buf.read_string()?;

        Ok(Self {
            unique_entity_id,
            runtime_entity_id,
            position,
            direction,
            motive,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = AddPaintingPacket::new(
            12345,
            67890,
            Vector3f::new(100.0, 64.0, -200.0),
            2, // North
            "Kebab",
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddPaintingPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.runtime_entity_id, 67890);
        // Position is truncated to int in v291
        assert_eq!(decoded.position.x as i32, 100);
        assert_eq!(decoded.position.y as i32, 64);
        assert_eq!(decoded.position.z as i32, -200);
        assert_eq!(decoded.direction, 2);
        assert_eq!(decoded.motive, "Kebab");
    }

    #[test]
    fn test_roundtrip_v361() {
        let original = AddPaintingPacket::new(
            999,
            888,
            Vector3f::new(50.5, 32.25, -100.75),
            1, // West
            "Aztec",
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddPaintingPacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.unique_entity_id, 999);
        assert_eq!(decoded.runtime_entity_id, 888);
        assert!((decoded.position.x - 50.5).abs() < 0.001);
        assert!((decoded.position.y - 32.25).abs() < 0.001);
        assert!((decoded.position.z - (-100.75)).abs() < 0.001);
        assert_eq!(decoded.direction, 1);
        assert_eq!(decoded.motive, "Aztec");
    }

    #[test]
    fn test_direction_values() {
        // Test all 4 directions
        for direction in 0..4 {
            let original = AddPaintingPacket::new(
                1,
                1,
                Vector3f::new(0.0, 0.0, 0.0),
                direction,
                "Test",
            );

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 361).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = AddPaintingPacket::deserialize(&mut read_buf, 361).unwrap();

            assert_eq!(decoded.direction, direction);
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AddPaintingPacket::packet_id(), 22);
    }
}
