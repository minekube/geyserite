//! Transfer packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TransferPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TransferPacket.java
//!
//! Packet ID: 85

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::start_game::{read_gatherings_configuration, write_gatherings_configuration, GatheringsConfigurationJoinInfo};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 85
///
/// Sent by the server to transfer a player to another server.
/// Used for cross-server transfer in server networks.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/TransferPacket.java
#[derive(Debug, Clone, Default)]
pub struct TransferPacket {
    /// The target server address (hostname or IP)
    pub address: String,

    /// The target server port
    pub port: u16,

    /// Whether to reload the world on transfer
    /// Only present in v729+
    pub reload_world: bool,

    /// Gatherings configuration for the join, if any (v2168+).
    pub gatherings_configuration_join_info: Option<GatheringsConfigurationJoinInfo>,
}

impl TransferPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 85;

    /// Create a new TransferPacket
    pub fn new(address: impl Into<String>, port: u16) -> Self {
        Self {
            address: address.into(),
            port,
            reload_world: false,
            gatherings_configuration_join_info: None,
        }
    }

    /// Create a new TransferPacket with reload_world flag (v729+)
    pub fn with_reload(address: impl Into<String>, port: u16, reload_world: bool) -> Self {
        Self {
            address: address.into(),
            port,
            reload_world,
            gatherings_configuration_join_info: None,
        }
    }
}

impl VersionedPacket for TransferPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Address as length-prefixed string
        buf.write_string(&self.address);

        // Port as little-endian u16
        buf.put_u16_le(self.port);

        // reload_world added in v729
        if version >= 729 {
            buf.put_u8(if self.reload_world { 1 } else { 0 });
        }

        // gatherings_configuration_join_info added in v2168
        if version >= 2168 {
            buf.write_bool(self.gatherings_configuration_join_info.is_some());
            if let Some(configuration) = &self.gatherings_configuration_join_info {
                write_gatherings_configuration(buf, configuration)?;
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let address = buf.read_string()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let port = buf.get_u16_le();

        // reload_world added in v729
        let reload_world = if version >= 729 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() != 0
        } else {
            false
        };

        // gatherings_configuration_join_info added in v2168
        let gatherings_configuration_join_info = if version >= 2168 {
            if buf.read_bool()? {
                Some(read_gatherings_configuration(buf)?)
            } else {
                None
            }
        } else {
            None
        };

        Ok(Self {
            address,
            port,
            reload_world,
            gatherings_configuration_join_info,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transfer_roundtrip_v291() {
        let original = TransferPacket::new("play.server.com", 19132);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TransferPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.address, "play.server.com");
        assert_eq!(decoded.port, 19132);
        assert!(!decoded.reload_world); // Not present in v291
    }

    #[test]
    fn test_transfer_roundtrip_v729() {
        let original = TransferPacket::with_reload("hub.example.net", 25565, true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TransferPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.address, "hub.example.net");
        assert_eq!(decoded.port, 25565);
        assert!(decoded.reload_world);
    }

    #[test]
    fn test_transfer_roundtrip_v2168_with_gatherings_configuration() {
        let mut original = TransferPacket::with_reload("hub.example.net", 25565, true);
        original.gatherings_configuration_join_info = Some(GatheringsConfigurationJoinInfo {
            experience_id: uuid::Uuid::from_u128(1),
            experience_name: "experience".to_string(),
            world_id: uuid::Uuid::from_u128(2),
            world_name: "world".to_string(),
            creator_id: "creator".to_string(),
            target_id: uuid::Uuid::from_u128(3),
            scenario_id: "scenario".to_string(),
            server_id: "server".to_string(),
        });

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TransferPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.address, "hub.example.net");
        assert_eq!(decoded.port, 25565);
        assert!(decoded.reload_world);
        assert_eq!(decoded.gatherings_configuration_join_info, original.gatherings_configuration_join_info);
    }

    #[test]
    fn test_transfer_roundtrip_v2168_without_gatherings_configuration() {
        let original = TransferPacket::with_reload("hub.example.net", 25565, false);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TransferPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.gatherings_configuration_join_info, None);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(TransferPacket::packet_id(), 85);
        assert_eq!(TransferPacket::PACKET_ID, 85);
    }
}
