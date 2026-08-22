//! Dimension data packet
//!
//! Sends dimension definitions to the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DimensionDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DimensionDataPacket.java
//!
//! Packet ID: 180 (since v503)

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Definition of a dimension
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DimensionDefinition {
    /// Dimension identifier (e.g., "minecraft:overworld")
    pub id: String,

    /// Maximum Y coordinate
    pub maximum_height: i32,

    /// Minimum Y coordinate
    pub minimum_height: i32,

    /// Generator type
    pub generator_type: i32,

    /// Dimension type, added by `DimensionDataSerializer_v975`.
    pub dimension_type: i32,

    /// Resource pack this dimension was defined by, added by `DimensionDataSerializer_v2168`.
    pub pack_id: uuid::Uuid,
}

impl DimensionDefinition {
    /// Create a new dimension definition
    pub fn new(
        id: impl Into<String>,
        maximum_height: i32,
        minimum_height: i32,
        generator_type: i32,
    ) -> Self {
        Self {
            id: id.into(),
            maximum_height,
            minimum_height,
            generator_type,
            dimension_type: 0,
            pack_id: uuid::Uuid::nil(),
        }
    }

    /// Create the overworld dimension
    pub fn overworld() -> Self {
        Self::new("minecraft:overworld", 320, -64, 1)
    }

    /// Create the nether dimension
    pub fn nether() -> Self {
        Self::new("minecraft:nether", 128, 0, 2)
    }

    /// Create the end dimension
    pub fn the_end() -> Self {
        Self::new("minecraft:the_end", 256, 0, 2)
    }
}

/// Packet ID: 180
///
/// Sends a list of dimension definitions to the client.
/// Sent before StartGamePacket in the login sequence.
///
/// Note: As of 1.18.30, the client only supports "minecraft:overworld".
///
/// @since v503
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/DimensionDataPacket.java
#[derive(Debug, Clone, Default)]
pub struct DimensionDataPacket {
    /// List of dimension definitions
    pub definitions: Vec<DimensionDefinition>,
}

impl BedrockPacket for DimensionDataPacket {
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

impl VersionedPacket for DimensionDataPacket {
    fn packet_id() -> u32 {
        180
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.definitions.len() as u32);
        for def in &self.definitions {
            buf.write_string(&def.id);
            buf.write_var_int(def.maximum_height);
            buf.write_var_int(def.minimum_height);
            buf.write_var_int(def.generator_type);
            if version >= 975 {
                buf.write_var_int(def.dimension_type);
            }
            if version >= 2168 {
                buf.write_uuid(&def.pack_id);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut definitions = Vec::with_capacity(count.min(16));

        for _ in 0..count {
            let id = buf.read_string()?;
            let maximum_height = buf.read_var_int()?;
            let minimum_height = buf.read_var_int()?;
            let generator_type = buf.read_var_int()?;
            let dimension_type = if version >= 975 {
                buf.read_var_int()?
            } else {
                0
            };
            let pack_id = if version >= 2168 {
                buf.read_uuid()?
            } else {
                uuid::Uuid::nil()
            };

            definitions.push(DimensionDefinition {
                id,
                maximum_height,
                minimum_height,
                generator_type,
                dimension_type,
                pack_id,
            });
        }

        Ok(Self { definitions })
    }
}

impl DimensionDataPacket {
    /// Create a new packet with dimension definitions
    pub fn new(definitions: Vec<DimensionDefinition>) -> Self {
        Self { definitions }
    }

    /// Create a packet with default vanilla dimensions
    pub fn vanilla() -> Self {
        Self {
            definitions: vec![
                DimensionDefinition::overworld(),
                DimensionDefinition::nether(),
                DimensionDefinition::the_end(),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dimension_data_roundtrip() {
        let original = DimensionDataPacket::vanilla();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 503).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DimensionDataPacket::deserialize(&mut read_buf, 503).unwrap();

        assert_eq!(decoded.definitions.len(), 3);
        assert_eq!(decoded.definitions[0].id, "minecraft:overworld");
        assert_eq!(decoded.definitions[0].maximum_height, 320);
        assert_eq!(decoded.definitions[0].minimum_height, -64);
        assert_eq!(decoded.definitions[1].id, "minecraft:nether");
        assert_eq!(decoded.definitions[2].id, "minecraft:the_end");
    }

    #[test]
    fn test_empty_definitions() {
        let original = DimensionDataPacket::new(Vec::new());

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 503).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DimensionDataPacket::deserialize(&mut read_buf, 503).unwrap();

        assert!(decoded.definitions.is_empty());
    }

    #[test]
    fn test_v975_dimension_type_boundary() {
        let packet = DimensionDataPacket {
            definitions: vec![DimensionDefinition {
                id: "minecraft:overworld".to_owned(),
                maximum_height: 320,
                minimum_height: -64,
                generator_type: 1,
                dimension_type: 7,
                pack_id: uuid::Uuid::nil(),
            }],
        };
        let mut pre_v975 = BytesMut::new();
        packet.serialize(&mut pre_v975, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_eq!(v975.len(), pre_v975.len() + 1);
        let decoded = DimensionDataPacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert_eq!(decoded.definitions[0].dimension_type, 7);
    }

    #[test]
    fn test_v2168_pack_id_boundary() {
        let pack_id = uuid::Uuid::from_u128(0x1234_5678_9abc_def0_1234_5678_9abc_def0);
        let packet = DimensionDataPacket {
            definitions: vec![DimensionDefinition {
                id: "minecraft:overworld".to_owned(),
                maximum_height: 320,
                minimum_height: -64,
                generator_type: 1,
                dimension_type: 7,
                pack_id,
            }],
        };

        let mut pre_v2168 = BytesMut::new();
        packet.serialize(&mut pre_v2168, 1001).unwrap();
        let mut v2168 = BytesMut::new();
        packet.serialize(&mut v2168, 2168).unwrap();
        assert_eq!(v2168.len(), pre_v2168.len() + 16);

        let decoded = DimensionDataPacket::deserialize(&mut v2168.freeze(), 2168).unwrap();
        assert_eq!(decoded.definitions[0].pack_id, pack_id);

        let decoded_pre = DimensionDataPacket::deserialize(&mut pre_v2168.freeze(), 1001).unwrap();
        assert_eq!(decoded_pre.definitions[0].pack_id, uuid::Uuid::nil());
    }
}
