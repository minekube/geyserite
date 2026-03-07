//! Block entity data packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
//!
//! Serializers: v291 (unchanged through all versions)
//!
//! Packet ID: 56
//!
//! This packet is sent to update the data of a block entity (tile entity) like
//! signs, chests, banners, etc.

use bytes::{Bytes, BytesMut};

use crate::packet::inventory_transaction::BlockPosition;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use crate::types::ProtocolError;

/// Packet ID: 56
///
/// Sent to update the NBT data of a block entity at a specific position.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
#[derive(Debug, Clone, Default)]
pub struct BlockEntityDataPacket {
    /// Position of the block entity in the world
    pub block_position: BlockPosition,

    /// NBT data as raw bytes for efficient roundtrip serialization.
    /// Stores the complete NBT compound tag with block entity data in
    /// Bedrock Little-Endian format.
    pub data: Vec<u8>,
}

impl BlockEntityDataPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 56;

    /// Create a new empty BlockEntityDataPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with position and data
    pub fn with_data(position: BlockPosition, data: Vec<u8>) -> Self {
        Self {
            block_position: position,
            data,
        }
    }
}

impl BedrockPacket for BlockEntityDataPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::BlockEntityData
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for BlockEntityDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write block position
        self.block_position.serialize(buf);

        // Write NBT data (empty compound if none)
        write_network_nbt_compound_raw(buf, &self.data);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read block position
        let block_position = BlockPosition::deserialize(buf)?;

        // Read NBT data, preserving raw bytes
        let data = read_network_nbt_compound_raw(buf)?;

        Ok(Self {
            block_position,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let packet = BlockEntityDataPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BlockEntityDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.block_position.x, 0);
        assert_eq!(decoded.block_position.y, 0);
        assert_eq!(decoded.block_position.z, 0);
    }

    #[test]
    fn test_roundtrip_with_position() {
        let packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(50, 100, -50),
            data: Vec::new(),
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BlockEntityDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.block_position.x, 50);
        assert_eq!(decoded.block_position.y, 100);
        assert_eq!(decoded.block_position.z, -50);
    }

    #[test]
    fn test_roundtrip_with_nbt_data() {
        // Create NBT compound with sign text
        let nbt_data = vec![
            10,       // Compound tag type
            0, 0,     // Empty name (LE short)
            8,        // String tag
            4, 0,     // Name length = 4
            b'T', b'e', b'x', b't', // Name = "Text"
            12, 0,    // String length = 12
            b'H', b'e', b'l', b'l', b'o', b' ', b'W', b'o', b'r', b'l', b'd', b'!',
            0,        // End tag
        ];

        let packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(10, 20, 30),
            data: nbt_data.clone(),
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BlockEntityDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.block_position.x, 10);
        assert_eq!(decoded.block_position.y, 20);
        assert_eq!(decoded.block_position.z, 30);
        assert_eq!(decoded.data, nbt_data);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(BlockEntityDataPacket::PACKET_ID, 56);
        assert_eq!(BlockEntityDataPacket::packet_id(), 56);
    }

    #[test]
    fn test_packet_type() {
        let packet = BlockEntityDataPacket::new();
        assert_eq!(packet.packet_type(), BedrockPacketType::BlockEntityData);
    }
}
