//! Open sign packet
//!
//! Opens a sign editing interface for the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/OpenSignPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/OpenSignPacket.java
//!
//! Packet ID: 303

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::packet::network_chunk_publisher_update::BlockPos;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 303
///
/// Tells the client to open the sign editing interface at a specific position.
/// The `is_front` field determines which side of the sign the client should edit.
///
/// ## Version History
/// - v291: Base format
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/OpenSignPacket.java
#[derive(Debug, Clone, Default)]
pub struct OpenSignPacket {
    /// Position of the sign block
    pub position: BlockPos,

    /// Whether to edit the front side (true) or back side (false)
    pub is_front: bool,
}

impl OpenSignPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 303;

    /// Create a new OpenSignPacket
    pub fn new(position: BlockPos, is_front: bool) -> Self {
        Self { position, is_front }
    }

    /// Create a packet to edit the front side of a sign
    pub fn front(x: i32, y: i32, z: i32) -> Self {
        Self::new(BlockPos::new(x, y, z), true)
    }

    /// Create a packet to edit the back side of a sign
    pub fn back(x: i32, y: i32, z: i32) -> Self {
        Self::new(BlockPos::new(x, y, z), false)
    }
}

impl VersionedPacket for OpenSignPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Block position: x,z signed VarInt, y unsigned VarInt
        // Matches CloudburstMC helper.writeBlockPosition()
        buf.write_var_int(self.position.x);
        buf.write_unsigned_var_int(self.position.y as u32);
        buf.write_var_int(self.position.z);
        buf.write_bool(self.is_front);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let x = buf.read_var_int()?;
        let y = buf.read_unsigned_var_int()? as i32;
        let z = buf.read_var_int()?;
        let is_front = buf.read_bool()?;
        Ok(Self {
            position: BlockPos::new(x, y, z),
            is_front,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use crate::packet::VersionedPacket;

    #[test]
    fn test_open_sign_packet_roundtrip() {
        let packet = OpenSignPacket::front(100, 64, -200);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = OpenSignPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.position.x, 100);
        assert_eq!(decoded.position.y, 64);
        assert_eq!(decoded.position.z, -200);
        assert!(decoded.is_front);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(OpenSignPacket::packet_id(), 303);
        assert_eq!(OpenSignPacket::PACKET_ID, 303);
    }
}
