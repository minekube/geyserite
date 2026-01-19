//! Player fog packet
//!
//! Tracks the current fog effects applied to a client from /fog command.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerFogPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerFogPacket.java
//!
//! Serializers: v419 (first introduced)
//!
//! Packet ID: 160

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 160
///
/// Tracks the current fog effects applied to a client.
/// The fog stack contains fog effect identifiers from the /fog command.
///
/// ## Version History
/// - v419: First introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerFogPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerFogPacket {
    /// Fog stack containing fog effect identifiers (e.g., "minecraft:fog_ocean")
    pub fog_stack: Vec<String>,
}

impl PlayerFogPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 160;

    /// Create a new empty PlayerFogPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with fog stack
    pub fn with_fog_stack(fog_stack: Vec<String>) -> Self {
        Self { fog_stack }
    }

    /// Add a fog effect to the stack
    pub fn push(&mut self, fog_id: impl Into<String>) {
        self.fog_stack.push(fog_id.into());
    }
}

impl BedrockPacket for PlayerFogPacket {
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

impl VersionedPacket for PlayerFogPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write array: length + each fog effect as string
        buf.write_unsigned_var_int(self.fog_stack.len() as u32);
        for fog_effect in &self.fog_stack {
            buf.write_string(fog_effect);
        }
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read array length
        let count = buf.read_unsigned_var_int()? as usize;

        // Read each fog effect
        let mut fog_stack = Vec::with_capacity(count);
        for _ in 0..count {
            fog_stack.push(buf.read_string()?);
        }

        Ok(Self { fog_stack })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let packet = PlayerFogPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerFogPacket::deserialize(&mut read_buf, 419).unwrap();

        assert!(decoded.fog_stack.is_empty());
    }

    #[test]
    fn test_roundtrip_with_fog() {
        let packet = PlayerFogPacket::with_fog_stack(vec![
            "minecraft:fog_ocean".to_string(),
            "minecraft:fog_hell".to_string(),
            "minecraft:fog_the_end".to_string(),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerFogPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.fog_stack.len(), 3);
        assert_eq!(decoded.fog_stack[0], "minecraft:fog_ocean");
        assert_eq!(decoded.fog_stack[1], "minecraft:fog_hell");
        assert_eq!(decoded.fog_stack[2], "minecraft:fog_the_end");
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerFogPacket::PACKET_ID, 160);
        assert_eq!(PlayerFogPacket::packet_id(), 160);
    }
}
