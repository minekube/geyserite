//! Remove volume entity packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveVolumeEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RemoveVolumeEntityPacket.java
//!
//! Packet ID: 167

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 167
///
/// Sent to remove a volume entity (fog volume, etc.) from the client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveVolumeEntityPacket.java
#[derive(Debug, Clone, Default)]
pub struct RemoveVolumeEntityPacket {
    /// The ID of the volume entity to remove
    pub id: u32,

    /// The dimension ID (v503+)
    pub dimension: i32,
}

impl RemoveVolumeEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 167;

    /// Create a new RemoveVolumeEntityPacket
    pub fn new(id: u32) -> Self {
        Self { id, dimension: 0 }
    }

    /// Create a new RemoveVolumeEntityPacket with dimension (v503+)
    pub fn with_dimension(id: u32, dimension: i32) -> Self {
        Self { id, dimension }
    }
}

impl VersionedPacket for RemoveVolumeEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.id);

        // dimension added in v503
        if version >= 503 {
            buf.write_var_int(self.dimension);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let id = buf.read_unsigned_var_int()?;

        let dimension = if version >= 503 {
            buf.read_var_int()?
        } else {
            0
        };

        Ok(Self { id, dimension })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v440() {
        let original = RemoveVolumeEntityPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RemoveVolumeEntityPacket::deserialize(&mut read_buf, 440).unwrap();

        assert_eq!(decoded.id, 12345);
        assert_eq!(decoded.dimension, 0);
    }

    #[test]
    fn test_roundtrip_v503() {
        let original = RemoveVolumeEntityPacket::with_dimension(999, 2);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 503).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RemoveVolumeEntityPacket::deserialize(&mut read_buf, 503).unwrap();

        assert_eq!(decoded.id, 999);
        assert_eq!(decoded.dimension, 2);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(RemoveVolumeEntityPacket::packet_id(), 167);
    }
}
