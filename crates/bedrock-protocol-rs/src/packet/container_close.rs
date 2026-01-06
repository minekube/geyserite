//! Container close packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerClosePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ContainerClosePacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/ContainerCloseSerializer_v291.java
//! - v419: org/cloudburstmc/protocol/bedrock/codec/v419/serializer/ContainerCloseSerializer_v419.java
//! - v685: org/cloudburstmc/protocol/bedrock/codec/v685/serializer/ContainerCloseSerializer_v685.java
//!
//! Packet ID: 47
//!
//! Tier 2 packet: Field ordering changes between versions.
//! - v291: id
//! - v419: id, serverInitiated
//! - v685: id, type, serverInitiated

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::container_open::ContainerType;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 47
///
/// Sent to close a container/inventory window.
///
/// ## Version History
/// - v291: Just the container window ID
/// - v419: Added server_initiated boolean
/// - v685: Added container type field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerClosePacket.java
#[derive(Debug, Clone, Default)]
pub struct ContainerClosePacket {
    /// Container window ID to close
    pub id: i8,

    /// Whether the close was initiated by the server (v419+)
    pub server_initiated: bool,

    /// Type of container being closed (v685+)
    pub container_type: ContainerType,
}

impl ContainerClosePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 47;

    /// Create a new ContainerClosePacket
    pub fn new(id: i8) -> Self {
        Self {
            id,
            server_initiated: false,
            container_type: ContainerType::default(),
        }
    }

    /// Create a server-initiated close packet
    pub fn server_close(id: i8) -> Self {
        Self {
            id,
            server_initiated: true,
            container_type: ContainerType::default(),
        }
    }

    /// Create a server-initiated close packet with container type (v685+)
    pub fn server_close_with_type(id: i8, container_type: ContainerType) -> Self {
        Self {
            id,
            server_initiated: true,
            container_type,
        }
    }
}

impl BedrockPacket for ContainerClosePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ContainerClose
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ContainerClosePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // All versions: container window ID (byte)
        buf.write_i8(self.id);

        // v685+: container type (byte) - inserted before server_initiated
        if version >= 685 {
            buf.write_i8(self.container_type.id());
        }

        // v419+: server initiated (boolean)
        if version >= 419 {
            buf.write_bool(self.server_initiated);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // All versions: container window ID (byte)
        let id = buf.read_i8()?;

        // v685+: container type (byte)
        let container_type = if version >= 685 {
            let type_id = buf.read_i8()?;
            ContainerType::from_id(type_id).unwrap_or_default()
        } else {
            ContainerType::default()
        };

        // v419+: server initiated (boolean)
        let server_initiated = if version >= 419 {
            buf.read_bool()?
        } else {
            false
        };

        Ok(Self {
            id,
            server_initiated,
            container_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = ContainerClosePacket::new(5);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerClosePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.id, 5);
        assert!(!decoded.server_initiated); // Not present in v291, defaults to false
    }

    #[test]
    fn test_roundtrip_v419() {
        let original = ContainerClosePacket::server_close(3);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerClosePacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.id, 3);
        assert!(decoded.server_initiated);
    }

    #[test]
    fn test_roundtrip_v685() {
        let original = ContainerClosePacket::server_close_with_type(7, ContainerType::Furnace);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 685).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerClosePacket::deserialize(&mut read_buf, 685).unwrap();

        assert_eq!(decoded.id, 7);
        assert_eq!(decoded.container_type, ContainerType::Furnace);
        assert!(decoded.server_initiated);
    }
}
