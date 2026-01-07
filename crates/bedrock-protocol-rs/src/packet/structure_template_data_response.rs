//! StructureTemplateDataResponsePacket - response to structure template data request
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataResponsePacket.java
//!
//! Serializers: v361, v388
//!
//! Packet ID: 132
//!
//! ## Version History
//! - v361: Base version with name, save, tag (conditional)
//! - v388: Added type field (StructureTemplateResponseType)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Structure template response type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/structure/StructureTemplateResponseType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StructureTemplateResponseType {
    #[default]
    None = 0,
    Export = 1,
    Query = 2,
    /// @since v560, @deprecated since v712
    Import = 3,
}

impl StructureTemplateResponseType {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Export,
            2 => Self::Query,
            3 => Self::Import,
            _ => Self::None,
        }
    }
}

/// Packet ID: 132
///
/// Response to a structure template data request, containing structure data as NBT.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureTemplateDataResponsePacket.java
#[derive(Debug, Clone, Default)]
pub struct StructureTemplateDataResponsePacket {
    /// Structure name
    pub name: String,
    /// Whether the structure should be saved
    pub save: bool,
    /// NBT data of the structure (raw bytes, only present if save is true)
    pub tag: Vec<u8>,
    /// Response type (v388+)
    pub response_type: StructureTemplateResponseType,
}

impl StructureTemplateDataResponsePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 132;

    /// Create a new StructureTemplateDataResponsePacket
    pub fn new() -> Self {
        Self::default()
    }
}

impl BedrockPacket for StructureTemplateDataResponsePacket {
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

impl VersionedPacket for StructureTemplateDataResponsePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Name
        buf.write_string(&self.name);

        // Save flag
        buf.put_u8(if self.save { 1 } else { 0 });

        // Tag (only if save is true)
        if self.save {
            buf.extend_from_slice(&self.tag);
        }

        // v388+: response type
        if version >= 388 {
            buf.put_u8(self.response_type as u8);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Name
        let name = buf.read_string()?;

        // Save flag
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let save = buf.get_u8() != 0;

        // Tag (only if save is true) - read remaining NBT data
        let tag = if save {
            // NBT data is variable length, we need to read it properly
            // For now, we'll store raw bytes - the NBT parsing would be done by the application
            // This is a simplification - full port parity would require proper NBT parsing
            // The tag goes until the response_type byte (or end of buffer for v361)
            if version >= 388 {
                // In v388+, we need to leave 1 byte for response_type
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                // Read all but the last byte (which is response_type)
                let tag_len = buf.remaining() - 1;
                buf.copy_to_bytes(tag_len).to_vec()
            } else {
                // v361: tag goes to end of buffer
                buf.copy_to_bytes(buf.remaining()).to_vec()
            }
        } else {
            Vec::new()
        };

        // v388+: response type
        let response_type = if version >= 388 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            StructureTemplateResponseType::from_u8(buf.get_u8())
        } else {
            StructureTemplateResponseType::None
        };

        Ok(Self {
            name,
            save,
            tag,
            response_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_id() {
        assert_eq!(StructureTemplateDataResponsePacket::packet_id(), 132);
    }

    #[test]
    fn test_roundtrip_v361_no_save() {
        let packet = StructureTemplateDataResponsePacket {
            name: "test_structure".to_string(),
            save: false,
            tag: Vec::new(),
            response_type: StructureTemplateResponseType::None,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StructureTemplateDataResponsePacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.name, "test_structure");
        assert!(!decoded.save);
        assert!(decoded.tag.is_empty());
    }

    #[test]
    fn test_roundtrip_v388_with_type() {
        let packet = StructureTemplateDataResponsePacket {
            name: "my_structure".to_string(),
            save: false,
            tag: Vec::new(),
            response_type: StructureTemplateResponseType::Export,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StructureTemplateDataResponsePacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.name, "my_structure");
        assert!(!decoded.save);
        assert_eq!(decoded.response_type, StructureTemplateResponseType::Export);
    }

    #[test]
    fn test_response_type_enum() {
        assert_eq!(StructureTemplateResponseType::from_u8(0), StructureTemplateResponseType::None);
        assert_eq!(StructureTemplateResponseType::from_u8(1), StructureTemplateResponseType::Export);
        assert_eq!(StructureTemplateResponseType::from_u8(2), StructureTemplateResponseType::Query);
        assert_eq!(StructureTemplateResponseType::from_u8(3), StructureTemplateResponseType::Import);
        assert_eq!(StructureTemplateResponseType::from_u8(99), StructureTemplateResponseType::None);
    }
}
