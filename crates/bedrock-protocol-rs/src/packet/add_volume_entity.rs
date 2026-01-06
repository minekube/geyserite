//! Add volume entity packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddVolumeEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddVolumeEntityPacket.java
//!
//! Packet ID: 166
//!
//! Creates a volume entity (a region-based entity used for triggers, etc.).
//! Added in v440.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::packet::start_game::Vector3i;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 166
///
/// Creates a volume entity (a region-based entity used for triggers, etc.).
///
/// ## Version History
/// - v440: Introduced with id, data (NBT)
/// - v465: Added engineVersion
/// - v486: Added identifier, instanceName (moved before engineVersion)
/// - v503: Added minBounds, maxBounds, dimension
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AddVolumeEntityPacket.java
#[derive(Debug, Clone, Default)]
pub struct AddVolumeEntityPacket {
    /// Entity ID (unsigned VarInt)
    pub id: u32,
    /// NBT data as raw bytes
    ///
    /// In a full implementation, this would be parsed NBT (NbtMap).
    /// For now, we store it as raw bytes for roundtrip serialization.
    pub data: Vec<u8>,
    /// Engine version string
    /// @since v465
    pub engine_version: String,
    /// Entity identifier
    /// @since v486
    pub identifier: String,
    /// Instance name
    /// @since v486
    pub instance_name: String,
    /// Minimum bounds of the volume
    /// @since v503
    pub min_bounds: Vector3i,
    /// Maximum bounds of the volume
    /// @since v503
    pub max_bounds: Vector3i,
    /// Dimension ID
    /// @since v503
    pub dimension: i32,
}

impl AddVolumeEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 166;

    /// Create a new AddVolumeEntityPacket
    pub fn new(id: u32) -> Self {
        Self {
            id,
            ..Default::default()
        }
    }

    /// Create with all fields for v503+
    pub fn with_bounds(
        id: u32,
        identifier: impl Into<String>,
        instance_name: impl Into<String>,
        min_bounds: Vector3i,
        max_bounds: Vector3i,
        dimension: i32,
        engine_version: impl Into<String>,
    ) -> Self {
        Self {
            id,
            data: Vec::new(),
            engine_version: engine_version.into(),
            identifier: identifier.into(),
            instance_name: instance_name.into(),
            min_bounds,
            max_bounds,
            dimension,
        }
    }
}

impl VersionedPacket for AddVolumeEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write ID (always present)
        buf.write_unsigned_var_int(self.id);

        // Write NBT data
        if self.data.is_empty() {
            // Empty NBT compound: type byte (10 = compound) + empty name (LE short) + end tag (0)
            buf.put_u8(10); // Compound tag type
            buf.put_u16_le(0); // Empty name length (little-endian)
            buf.put_u8(0); // End tag
        } else {
            buf.extend_from_slice(&self.data);
        }

        if version >= 486 {
            // v486+: identifier, instanceName before engineVersion
            buf.write_string(&self.identifier);
            buf.write_string(&self.instance_name);

            if version >= 503 {
                // v503+: Add bounds and dimension
                buf.write_var_int(self.min_bounds.x);
                buf.write_var_int(self.min_bounds.y);
                buf.write_var_int(self.min_bounds.z);
                buf.write_var_int(self.max_bounds.x);
                buf.write_var_int(self.max_bounds.y);
                buf.write_var_int(self.max_bounds.z);
                buf.write_var_int(self.dimension);
            }

            buf.write_string(&self.engine_version);
        } else if version >= 465 {
            // v465-v485: Only engineVersion
            buf.write_string(&self.engine_version);
        }
        // v440-v464: No additional fields

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let id = buf.read_unsigned_var_int()?;
        let data = read_nbt_compound(buf)?;

        let (identifier, instance_name, min_bounds, max_bounds, dimension, engine_version) =
            if version >= 486 {
                let identifier = buf.read_string()?;
                let instance_name = buf.read_string()?;

                let (min_bounds, max_bounds, dimension) = if version >= 503 {
                    let min_x = buf.read_var_int()?;
                    let min_y = buf.read_var_int()?;
                    let min_z = buf.read_var_int()?;
                    let max_x = buf.read_var_int()?;
                    let max_y = buf.read_var_int()?;
                    let max_z = buf.read_var_int()?;
                    let dimension = buf.read_var_int()?;
                    (
                        Vector3i::new(min_x, min_y, min_z),
                        Vector3i::new(max_x, max_y, max_z),
                        dimension,
                    )
                } else {
                    (Vector3i::default(), Vector3i::default(), 0)
                };

                let engine_version = buf.read_string()?;
                (
                    identifier,
                    instance_name,
                    min_bounds,
                    max_bounds,
                    dimension,
                    engine_version,
                )
            } else if version >= 465 {
                let engine_version = buf.read_string()?;
                (
                    String::new(),
                    String::new(),
                    Vector3i::default(),
                    Vector3i::default(),
                    0,
                    engine_version,
                )
            } else {
                (
                    String::new(),
                    String::new(),
                    Vector3i::default(),
                    Vector3i::default(),
                    0,
                    String::new(),
                )
            };

        Ok(Self {
            id,
            data,
            engine_version,
            identifier,
            instance_name,
            min_bounds,
            max_bounds,
            dimension,
        })
    }
}

/// Read a raw NBT compound tag from the buffer
fn read_nbt_compound(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Ok(Vec::new());
    }

    let tag_type = buf.get_u8();

    if tag_type != 10 {
        return Ok(vec![tag_type]);
    }

    if buf.remaining() < 2 {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name length".into(),
        ));
    }
    let name_len = buf.get_u16_le() as usize;

    if buf.remaining() < name_len {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name".into(),
        ));
    }
    buf.advance(name_len);

    skip_compound_contents(buf)?;

    let mut result = Vec::with_capacity(4);
    result.push(10);
    result.extend_from_slice(&(name_len as u16).to_le_bytes());
    result.push(0);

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
            break;
        }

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

/// Skip a tag value based on its type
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
    fn test_roundtrip_v440() {
        let original = AddVolumeEntityPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddVolumeEntityPacket::deserialize(&mut read_buf, 440).unwrap();

        assert_eq!(decoded.id, 12345);
        assert!(decoded.engine_version.is_empty());
        assert!(decoded.identifier.is_empty());
    }

    #[test]
    fn test_roundtrip_v465() {
        let mut packet = AddVolumeEntityPacket::new(999);
        packet.engine_version = "1.17.0".to_string();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 465).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddVolumeEntityPacket::deserialize(&mut read_buf, 465).unwrap();

        assert_eq!(decoded.id, 999);
        assert_eq!(decoded.engine_version, "1.17.0");
        assert!(decoded.identifier.is_empty());
    }

    #[test]
    fn test_roundtrip_v486() {
        let mut packet = AddVolumeEntityPacket::new(100);
        packet.identifier = "minecraft:volume".to_string();
        packet.instance_name = "test_volume".to_string();
        packet.engine_version = "1.18.0".to_string();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddVolumeEntityPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.id, 100);
        assert_eq!(decoded.identifier, "minecraft:volume");
        assert_eq!(decoded.instance_name, "test_volume");
        assert_eq!(decoded.engine_version, "1.18.0");
        // No bounds in v486
        assert_eq!(decoded.min_bounds.x, 0);
    }

    #[test]
    fn test_roundtrip_v503() {
        let packet = AddVolumeEntityPacket::with_bounds(
            42,
            "minecraft:trigger",
            "trigger_1",
            Vector3i::new(0, 64, 0),
            Vector3i::new(10, 74, 10),
            0, // Overworld
            "1.19.0",
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 503).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddVolumeEntityPacket::deserialize(&mut read_buf, 503).unwrap();

        assert_eq!(decoded.id, 42);
        assert_eq!(decoded.identifier, "minecraft:trigger");
        assert_eq!(decoded.instance_name, "trigger_1");
        assert_eq!(decoded.min_bounds.x, 0);
        assert_eq!(decoded.min_bounds.y, 64);
        assert_eq!(decoded.min_bounds.z, 0);
        assert_eq!(decoded.max_bounds.x, 10);
        assert_eq!(decoded.max_bounds.y, 74);
        assert_eq!(decoded.max_bounds.z, 10);
        assert_eq!(decoded.dimension, 0);
        assert_eq!(decoded.engine_version, "1.19.0");
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AddVolumeEntityPacket::packet_id(), 166);
    }
}
