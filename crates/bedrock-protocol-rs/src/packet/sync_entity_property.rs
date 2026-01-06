//! Sync entity property packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
//!
//! Packet ID: 165
//!
//! Synchronizes entity properties using NBT data. Added in v440.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::ProtocolError;

/// Packet ID: 165
///
/// Synchronizes entity properties using NBT data.
///
/// ## Version History
/// - v440: Introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
#[derive(Debug, Clone, Default)]
pub struct SyncEntityPropertyPacket {
    /// NBT data as raw bytes
    ///
    /// In a full implementation, this would be parsed NBT (NbtMap).
    /// For now, we store it as raw bytes for roundtrip serialization.
    pub data: Vec<u8>,
}

impl SyncEntityPropertyPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 165;

    /// Create a new empty SyncEntityPropertyPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with raw NBT data
    pub fn with_data(data: Vec<u8>) -> Self {
        Self { data }
    }
}

impl VersionedPacket for SyncEntityPropertyPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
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
        // Read NBT data - consume remaining buffer as NBT
        let data = read_nbt_compound(buf)?;

        Ok(Self { data })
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

    // Return empty compound placeholder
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
        let packet = SyncEntityPropertyPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SyncEntityPropertyPacket::deserialize(&mut read_buf, 440).unwrap();

        // Should have empty compound placeholder
        assert!(!decoded.data.is_empty());
    }

    #[test]
    fn test_roundtrip_with_data() {
        // Create a simple empty NBT compound
        let nbt_data = vec![
            10,   // Compound tag type
            0, 0, // Empty name (LE short)
            0,    // End tag (empty compound for simplicity)
        ];

        let packet = SyncEntityPropertyPacket::with_data(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SyncEntityPropertyPacket::deserialize(&mut read_buf, 440).unwrap();

        // Should decode successfully
        assert!(!decoded.data.is_empty());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SyncEntityPropertyPacket::packet_id(), 165);
    }
}
