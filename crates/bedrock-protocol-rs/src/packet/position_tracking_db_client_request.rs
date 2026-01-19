//! Position tracking DB client request packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBClientRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBClientRequestPacket.java
//!
//! Packet ID: 154

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Action type for position tracking requests
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PositionTrackingAction {
    /// Query a tracked position
    #[default]
    Query = 0,
}

impl PositionTrackingAction {
    /// Convert from u8 to PositionTrackingAction
    pub fn from_u8(value: u8) -> Result<Self, ProtocolError> {
        match value {
            0 => Ok(Self::Query),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 154
///
/// Sent by the client to query a position from the tracking database.
/// Used for lodestone and recovery compass tracking.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBClientRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct PositionTrackingDBClientRequestPacket {
    /// The action to perform
    pub action: PositionTrackingAction,
    /// The tracking ID to query
    pub tracking_id: i32,
}

impl PositionTrackingDBClientRequestPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 154;

    /// Create a new PositionTrackingDBClientRequestPacket
    pub fn new(tracking_id: i32) -> Self {
        Self {
            action: PositionTrackingAction::Query,
            tracking_id,
        }
    }
}

impl VersionedPacket for PositionTrackingDBClientRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.extend_from_slice(&[self.action as u8]);
        buf.write_var_int(self.tracking_id);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.is_empty() {
            return Err(ProtocolError::BufferUnderflow);
        }
        let action_byte = buf[0];
        *buf = buf.slice(1..);
        let action = PositionTrackingAction::from_u8(action_byte)?;
        let tracking_id = buf.read_var_int()?;
        Ok(Self { action, tracking_id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = PositionTrackingDBClientRequestPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PositionTrackingDBClientRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.action, PositionTrackingAction::Query);
        assert_eq!(decoded.tracking_id, 12345);
    }

    #[test]
    fn test_various_ids() {
        for id in [0, 1, 100, 1000, 65535] {
            let original = PositionTrackingDBClientRequestPacket::new(id);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 407).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = PositionTrackingDBClientRequestPacket::deserialize(&mut read_buf, 407).unwrap();

            assert_eq!(decoded.tracking_id, id);
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PositionTrackingDBClientRequestPacket::packet_id(), 154);
        assert_eq!(PositionTrackingDBClientRequestPacket::PACKET_ID, 154);
    }
}
