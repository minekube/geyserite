//! Show credits packet
//!
//! Triggers the end credits sequence for a player.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ShowCreditsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ShowCreditsPacket.java
//!
//! Serializers: v291
//!
//! Packet ID: 75

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Credits display status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum CreditsStatus {
    /// Start showing credits
    #[default]
    StartCredits = 0,
    /// End credits display
    EndCredits = 1,
}

impl CreditsStatus {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::StartCredits),
            1 => Some(Self::EndCredits),
            _ => None,
        }
    }
}

/// Packet ID: 75
///
/// Triggers the end credits sequence for a player.
///
/// ## Version History
/// - v291: Initial version (unchanged)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ShowCreditsPacket.java
#[derive(Debug, Clone, Default)]
pub struct ShowCreditsPacket {
    /// Runtime entity ID of the player
    pub runtime_entity_id: u64,
    /// Credits display status
    pub status: CreditsStatus,
}

impl ShowCreditsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 75;

    /// Create a start credits packet
    pub fn start(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            status: CreditsStatus::StartCredits,
        }
    }

    /// Create an end credits packet
    pub fn end(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            status: CreditsStatus::EndCredits,
        }
    }
}

impl BedrockPacket for ShowCreditsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ShowCredits
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ShowCreditsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.runtime_entity_id);
        buf.write_var_int(self.status as i32);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;
        let status_ordinal = buf.read_var_int()?;
        let status = CreditsStatus::from_ordinal(status_ordinal)
            .ok_or(ProtocolError::InvalidEnumValue(status_ordinal))?;

        Ok(Self {
            runtime_entity_id,
            status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_start() {
        let packet = ShowCreditsPacket::start(12345);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ShowCreditsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.status, CreditsStatus::StartCredits);
    }

    #[test]
    fn test_roundtrip_end() {
        let packet = ShowCreditsPacket::end(9999);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ShowCreditsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 9999);
        assert_eq!(decoded.status, CreditsStatus::EndCredits);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ShowCreditsPacket::PACKET_ID, 75);
        assert_eq!(ShowCreditsPacket::packet_id(), 75);
    }
}
