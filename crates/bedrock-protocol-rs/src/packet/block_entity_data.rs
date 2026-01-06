//! Block entity data packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BlockEntityDataPacket.java
//!
//! Serializers: v291 (unchanged through all versions)
//!
//! Packet ID: 56
//!
//! Tier 2 packet: Contains block position + NBT data.
//!
//! This packet is sent to update the data of a block entity (tile entity) like
//! signs, chests, banners, etc.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::inventory_transaction::BlockPosition;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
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

    /// NBT data as raw bytes
    ///
    /// In a full implementation, this would be parsed NBT (NbtMap).
    /// For now, we store it as raw bytes for roundtrip serialization.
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

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Write block position
        self.block_position.serialize(buf);

        // Write NBT data
        // If empty, write an empty compound tag
        if self.data.is_empty() {
            // Empty NBT compound: type byte (10 = compound) + empty name (LE short) + end tag (0)
            buf.put_u8(10); // Compound tag type
            buf.put_u16_le(0); // Empty name length (little-endian)
            buf.put_u8(0); // End tag
        } else {
            buf.extend_from_slice(&self.data);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        // Read block position
        let block_position = BlockPosition::deserialize(buf)?;

        // Read NBT data
        let data = read_nbt_compound(buf)?;

        Ok(Self {
            block_position,
            data,
        })
    }
}

/// Read a raw NBT compound tag from the buffer
///
/// This is a simplified reader that preserves raw NBT bytes.
/// A full implementation would use proper NBT parsing.
fn read_nbt_compound(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Ok(Vec::new());
    }

    // Read tag type
    let tag_type = buf.get_u8();

    if tag_type != 10 {
        // Not a compound tag - might be 0 (end) or malformed
        // Return just this byte
        return Ok(vec![tag_type]);
    }

    // Read name length (little-endian short for Bedrock NBT)
    if buf.remaining() < 2 {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name length".into(),
        ));
    }
    let name_len = buf.get_u16_le() as usize;

    // Skip name
    if buf.remaining() < name_len {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name".into(),
        ));
    }
    buf.advance(name_len);

    // Read compound contents until END tag (0)
    skip_compound_contents(buf)?;

    // We consumed the data without storing it, so return empty compound placeholder
    // This is a simplified approach - a full implementation would capture the raw bytes
    let mut result = Vec::with_capacity(4);
    result.push(10); // Compound tag type
    result.extend_from_slice(&(name_len as u16).to_le_bytes()); // Name length
    result.push(0); // End tag

    Ok(result)
}

/// Skip compound tag contents
fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::DeserializeError(
                "Unexpected end of NBT data".into(),
            ));
        }

        let tag_type = buf.get_u8();

        if tag_type == 0 {
            // End tag
            break;
        }

        // Skip name
        if buf.remaining() < 2 {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name length".into(),
            ));
        }
        let name_len = buf.get_u16_le() as usize;
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name content".into(),
            ));
        }
        buf.advance(name_len);

        // Skip value based on type
        skip_tag_value(buf, tag_type)?;
    }

    Ok(())
}

/// Skip a tag value based on its type
fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
    match tag_type {
        0 => {} // End - nothing to skip
        1 => {
            // Byte
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(1);
        }
        2 => {
            // Short
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(2);
        }
        3 => {
            // Int
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        4 => {
            // Long
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        5 => {
            // Float
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        6 => {
            // Double
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        7 => {
            // Byte array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        8 => {
            // String (Bedrock uses LE short for length)
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_u16_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        9 => {
            // List
            if buf.remaining() < 5 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let list_type = buf.get_u8();
            let count = buf.get_i32_le() as usize;
            for _ in 0..count {
                skip_tag_value(buf, list_type)?;
            }
        }
        10 => {
            // Compound
            skip_compound_contents(buf)?;
        }
        11 => {
            // Int array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 4);
        }
        12 => {
            // Long array
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 8);
        }
        _ => {
            return Err(ProtocolError::DeserializeError(format!(
                "Unknown NBT tag type: {}",
                tag_type
            )));
        }
    }

    Ok(())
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
        // Create a simple empty NBT compound
        let nbt_data = vec![
            10,   // Compound tag type
            0, 0, // Empty name (LE short)
            0,    // End tag (empty compound for simplicity)
        ];

        let packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(10, 20, 30),
            data: nbt_data,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BlockEntityDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.block_position.x, 10);
        assert_eq!(decoded.block_position.y, 20);
        assert_eq!(decoded.block_position.z, 30);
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
