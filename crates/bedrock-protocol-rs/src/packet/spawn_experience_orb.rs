//! SpawnExperienceOrbPacket - spawns experience orbs
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SpawnExperienceOrbPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SpawnExperienceOrbPacket.java
//!
//! Serializers: v291
//!
//! Packet ID: 66

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 66
///
/// Spawns experience orbs at a specific position in the world.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SpawnExperienceOrbPacket.java
#[derive(Debug, Clone, Default)]
pub struct SpawnExperienceOrbPacket {
    /// Position to spawn the experience orb
    pub position: (f32, f32, f32),
    /// Amount of experience in the orb
    pub amount: i32,
}

impl SpawnExperienceOrbPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 66;

    /// Create a new SpawnExperienceOrbPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with position and amount
    pub fn with_position_and_amount(position: (f32, f32, f32), amount: i32) -> Self {
        Self { position, amount }
    }
}

impl BedrockPacket for SpawnExperienceOrbPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // No specific type defined yet
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for SpawnExperienceOrbPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Position as 3 floats (Vector3f)
        buf.put_f32_le(self.position.0);
        buf.put_f32_le(self.position.1);
        buf.put_f32_le(self.position.2);

        // Amount as VarInt
        buf.write_var_int(self.amount);

        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Position as 3 floats (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Amount as VarInt
        let amount = buf.read_var_int()?;

        Ok(Self { position, amount })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_id() {
        assert_eq!(SpawnExperienceOrbPacket::packet_id(), 66);
    }

    #[test]
    fn test_roundtrip() {
        let packet = SpawnExperienceOrbPacket::with_position_and_amount(
            (100.5, 64.0, 200.25),
            50,
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SpawnExperienceOrbPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!((decoded.position.0 - 100.5).abs() < 0.001);
        assert!((decoded.position.1 - 64.0).abs() < 0.001);
        assert!((decoded.position.2 - 200.25).abs() < 0.001);
        assert_eq!(decoded.amount, 50);
    }

    #[test]
    fn test_default() {
        let packet = SpawnExperienceOrbPacket::new();
        assert_eq!(packet.position, (0.0, 0.0, 0.0));
        assert_eq!(packet.amount, 0);
    }
}
