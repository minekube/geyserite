//! Respawn packet
//!
//! Handles player respawn state and position.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RespawnPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RespawnPacket.java
//!
//! Serializers: v291, v388
//!
//! Packet ID: 45

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::play_sound::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Respawn state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum RespawnState {
    /// Server is searching for a spawn position
    #[default]
    ServerSearching = 0,
    /// Server has found spawn position
    ServerReady = 1,
    /// Client is ready to respawn
    ClientReady = 2,
}

impl RespawnState {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::ServerSearching),
            1 => Some(Self::ServerReady),
            2 => Some(Self::ClientReady),
            _ => None,
        }
    }
}

/// Packet ID: 45
///
/// Handles player respawn state and position.
///
/// ## Version History
/// - v291: Position only
/// - v388: Added state and runtimeEntityId
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RespawnPacket.java
#[derive(Debug, Clone, Default)]
pub struct RespawnPacket {
    /// Respawn position
    pub position: Vector3f,
    /// Respawn state (v388+)
    pub state: RespawnState,
    /// Runtime entity ID (v388+, only used server-bound)
    pub runtime_entity_id: u64,
}

impl RespawnPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 45;

    /// Create a new respawn packet with position
    pub fn new(position: Vector3f) -> Self {
        Self {
            position,
            state: RespawnState::ServerReady,
            runtime_entity_id: 0,
        }
    }

    /// Create a server ready respawn packet
    pub fn server_ready(position: Vector3f) -> Self {
        Self {
            position,
            state: RespawnState::ServerReady,
            runtime_entity_id: 0,
        }
    }

    /// Create a server searching respawn packet
    pub fn server_searching(position: Vector3f) -> Self {
        Self {
            position,
            state: RespawnState::ServerSearching,
            runtime_entity_id: 0,
        }
    }

    /// Create a client ready respawn packet
    pub fn client_ready(runtime_entity_id: u64) -> Self {
        Self {
            position: Vector3f::default(),
            state: RespawnState::ClientReady,
            runtime_entity_id,
        }
    }
}

impl BedrockPacket for RespawnPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Respawn
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for RespawnPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Vector3f position (3 little-endian floats)
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);

        // v388+: state and runtimeEntityId
        if version >= 388 {
            buf.put_u8(self.state as u8);
            buf.write_unsigned_var_long(self.runtime_entity_id);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Vector3f position
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };

        // v388+: state and runtimeEntityId
        let (state, runtime_entity_id) = if version >= 388 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let state_ordinal = buf.get_u8();
            let state = RespawnState::from_ordinal(state_ordinal)
                .ok_or(ProtocolError::InvalidEnumValue(state_ordinal as i32))?;
            let runtime_entity_id = buf.read_unsigned_var_long()?;
            (state, runtime_entity_id)
        } else {
            (RespawnState::ServerReady, 0)
        };

        Ok(Self {
            position,
            state,
            runtime_entity_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let packet = RespawnPacket::new(Vector3f::new(100.0, 64.0, -200.0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RespawnPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.position.x, 100.0);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.0);
    }

    #[test]
    fn test_roundtrip_v388() {
        let packet = RespawnPacket {
            position: Vector3f::new(50.0, 128.0, 75.0),
            state: RespawnState::ServerReady,
            runtime_entity_id: 12345,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RespawnPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.position.x, 50.0);
        assert_eq!(decoded.state, RespawnState::ServerReady);
        assert_eq!(decoded.runtime_entity_id, 12345);
    }

    #[test]
    fn test_client_ready() {
        let packet = RespawnPacket::client_ready(9999);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RespawnPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.state, RespawnState::ClientReady);
        assert_eq!(decoded.runtime_entity_id, 9999);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(RespawnPacket::PACKET_ID, 45);
        assert_eq!(RespawnPacket::packet_id(), 45);
    }
}
