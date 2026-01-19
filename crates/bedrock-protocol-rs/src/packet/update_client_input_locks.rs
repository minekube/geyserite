//! Update client input locks packet
//!
//! Controls which inputs are locked on the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateClientInputLocksPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateClientInputLocksPacket.java
//!
//! Packet ID: 196 (since v560)

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 196
///
/// Updates which input components are locked on the client.
/// The lock_component_data is a bitfield controlling various input locks.
///
/// @since v560
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateClientInputLocksPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateClientInputLocksPacket {
    /// Bitfield of locked input components
    pub lock_component_data: u32,

    /// Server position for reference
    pub server_position: Vector3f,
}

impl BedrockPacket for UpdateClientInputLocksPacket {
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

impl VersionedPacket for UpdateClientInputLocksPacket {
    fn packet_id() -> u32 {
        196
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.lock_component_data);
        buf.write_float_le(self.server_position.x);
        buf.write_float_le(self.server_position.y);
        buf.write_float_le(self.server_position.z);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let lock_component_data = buf.read_unsigned_var_int()?;
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;

        Ok(Self {
            lock_component_data,
            server_position: Vector3f { x, y, z },
        })
    }
}

impl UpdateClientInputLocksPacket {
    /// Create a new packet with specific locks
    pub fn new(lock_component_data: u32, server_position: Vector3f) -> Self {
        Self {
            lock_component_data,
            server_position,
        }
    }

    /// Create a packet with all inputs unlocked
    pub fn unlocked(position: Vector3f) -> Self {
        Self::new(0, position)
    }
}

/// Input lock component flags
pub mod input_locks {
    pub const CAMERA: u32 = 1 << 0;
    pub const MOVEMENT: u32 = 1 << 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_client_input_locks_roundtrip() {
        let original = UpdateClientInputLocksPacket::new(
            input_locks::CAMERA | input_locks::MOVEMENT,
            Vector3f::new(100.5, 64.0, -200.25),
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 560).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateClientInputLocksPacket::deserialize(&mut read_buf, 560).unwrap();

        assert_eq!(decoded.lock_component_data, input_locks::CAMERA | input_locks::MOVEMENT);
        assert_eq!(decoded.server_position.x, 100.5);
        assert_eq!(decoded.server_position.y, 64.0);
        assert_eq!(decoded.server_position.z, -200.25);
    }

    #[test]
    fn test_unlocked() {
        let original = UpdateClientInputLocksPacket::unlocked(Vector3f::new(0.0, 0.0, 0.0));
        assert_eq!(original.lock_component_data, 0);
    }
}
