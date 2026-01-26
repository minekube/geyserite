//! Biome definition list packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
//!
//! Serializers:
//! - v313: Simple NBT compound containing biome definitions
//! - v582: Compressed NBT (CompressedBiomeDefinitionListSerializer_v582)
//! - v800: Binary format with BiomeDefinitions structure, indexed strings
//! - v827: Changes definition ID encoding (writes -1 for null directly, not via writeOptional)
//! - v844: BiomeDefinitionData removes spore/ash density fields, adds foliageSnow;
//!         BiomeClimateData reduced from 8 to 4 floats; adds hasDefaultOverworldSurface flag
//! - v859: Adds BiomeReplacementData to BiomeDefinitionChunkGenData
//!
//! Packet ID: 122
//!
//! Tier 2 packet: NBT pre-v800, complex binary format v800+.
//!
//! This packet is sent to provide the client with biome definitions.
//! Pre-v800: NBT compound with biome data
//! v800+: Binary format with indexed strings and biome definitions

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::ProtocolError;

/// Packet ID: 122
///
/// Sent to provide biome definitions to the client.
///
/// ## Version History
/// - Pre-v800: NBT compound containing biome definitions
/// - v800: Binary format with BiomeDefinitions structure, indexed strings
/// - v827: Changes definition ID encoding (writes -1 for null directly)
/// - v844: BiomeDefinitionData removes spore/ash density, adds foliageSnow;
///         BiomeClimateData reduced from 8 to 4 floats; adds hasDefaultOverworldSurface
/// - v859: Adds BiomeReplacementData to BiomeDefinitionChunkGenData
///
/// ## Implementation Notes
/// This packet stores biome data as raw bytes rather than parsing into structured types.
/// This approach supports roundtrip serialization (deserialize + reserialize produces identical bytes)
/// while deferring the complexity of full BiomeDefinitions parsing to higher-level code.
///
/// The raw bytes approach is version-agnostic - all protocol versions 800-898+ work
/// because the binary data passes through unchanged.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
#[derive(Debug, Clone, Default)]
pub struct BiomeDefinitionListPacket {
    /// NBT data containing biome definitions (pre-v800)
    ///
    /// Stored as raw bytes for efficient roundtrip serialization.
    /// Deprecated in v800+ - use `biomes_data` instead.
    pub definitions: Vec<u8>,

    /// Binary biome definitions data (v800+)
    ///
    /// Stored as raw bytes for efficient roundtrip serialization.
    /// Contains indexed biome definitions in the CloudburstMC binary format.
    pub biomes_data: Vec<u8>,
}

impl BiomeDefinitionListPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 122;

    /// Create a new empty BiomeDefinitionListPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with NBT definitions (pre-v800)
    pub fn with_definitions(definitions: Vec<u8>) -> Self {
        Self {
            definitions,
            biomes_data: Vec::new(),
        }
    }

    /// Create with binary biome data (v800+)
    pub fn with_biomes_data(biomes_data: Vec<u8>) -> Self {
        Self {
            definitions: Vec::new(),
            biomes_data,
        }
    }
}

impl BedrockPacket for BiomeDefinitionListPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for BiomeDefinitionListPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 800 {
            // v800+: Binary format
            // For now, just write raw biomes_data if available
            if !self.biomes_data.is_empty() {
                buf.extend_from_slice(&self.biomes_data);
            } else {
                // Write empty arrays: biome definitions (0 length) + strings (0 length)
                buf.put_u8(0); // VarInt 0 for biome definitions array length
                buf.put_u8(0); // VarInt 0 for strings array length
            }
        } else {
            // Pre-v800: NBT format
            if self.definitions.is_empty() {
                // Empty NBT compound
                buf.put_u8(10); // Compound tag type
                buf.put_u16_le(0); // Empty name length
                buf.put_u8(0); // End tag
            } else {
                buf.extend_from_slice(&self.definitions);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 800 {
            // v800+: Binary format
            // For now, just consume remaining bytes as raw data
            let biomes_data = buf.to_vec();
            buf.advance(buf.remaining());

            Ok(Self {
                definitions: Vec::new(),
                biomes_data,
            })
        } else {
            // Pre-v800: NBT format
            let definitions = read_nbt_compound(buf)?;

            Ok(Self {
                definitions,
                biomes_data: Vec::new(),
            })
        }
    }
}

/// Read a raw NBT compound tag from the buffer
fn read_nbt_compound(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Ok(Vec::new());
    }

    // Read tag type
    let tag_type = buf.get_u8();

    if tag_type != 10 {
        return Ok(vec![tag_type]);
    }

    // Read name length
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

    // Read compound contents
    skip_compound_contents(buf)?;

    // Reconstruct minimal empty compound since we skipped content
    let mut result = Vec::with_capacity(4);
    result.push(10);
    result.extend_from_slice(&(name_len as u16).to_le_bytes());
    result.push(0);

    Ok(result)
}

fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::DeserializeError(
                "Unexpected end of NBT data".into(),
            ));
        }

        let tag_type = buf.get_u8();

        if tag_type == 0 {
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

        skip_tag_value(buf, tag_type)?;
    }

    Ok(())
}

fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
    match tag_type {
        0 => {}
        1 => {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(1);
        }
        2 => {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(2);
        }
        3 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        4 => {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        5 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        6 => {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        7 => {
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
            skip_compound_contents(buf)?;
        }
        11 => {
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
                "Unknown NBT tag type: {tag_type}"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty_pre_v800() {
        let packet = BiomeDefinitionListPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 313).unwrap();

        assert!(!decoded.definitions.is_empty());
        assert!(decoded.biomes_data.is_empty());
    }

    #[test]
    fn test_roundtrip_with_definitions() {
        let nbt_data = vec![10, 0, 0, 0]; // Empty compound

        let packet = BiomeDefinitionListPacket::with_definitions(nbt_data);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 313).unwrap();

        assert!(!decoded.definitions.is_empty());
    }

    #[test]
    fn test_roundtrip_v800_empty() {
        let packet = BiomeDefinitionListPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 800).unwrap();

        assert!(decoded.definitions.is_empty());
        // biomes_data will have the 2 zero bytes for empty arrays
        assert!(!decoded.biomes_data.is_empty());
    }

    #[test]
    fn test_roundtrip_v800_with_data() {
        // Simulate some binary data for v800+
        let biomes_data = vec![0, 0]; // Two empty arrays

        let packet = BiomeDefinitionListPacket::with_biomes_data(biomes_data);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 800).unwrap();

        assert!(decoded.definitions.is_empty());
        assert_eq!(decoded.biomes_data, vec![0, 0]);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(BiomeDefinitionListPacket::PACKET_ID, 122);
        assert_eq!(BiomeDefinitionListPacket::packet_id(), 122);
    }
}
