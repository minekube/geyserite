//! Set entity motion packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityMotionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetEntityMotionPacket.java
//!
//! Packet ID: 40

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::packet::play_sound::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 40
///
/// Sent by the server to set an entity's velocity/motion.
/// Used for knockback, explosions, and other physics effects.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityMotionPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetEntityMotionPacket {
    /// The runtime entity ID of the entity to update
    pub runtime_entity_id: u64,

    /// The motion/velocity vector (blocks per tick)
    pub motion: Vector3f,

    /// The server tick when this motion was set
    /// Only present in v662+
    pub tick: u64,
}

impl SetEntityMotionPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 40;

    /// Create a new SetEntityMotionPacket
    pub fn new(runtime_entity_id: u64, motion: Vector3f) -> Self {
        Self {
            runtime_entity_id,
            motion,
            tick: 0,
        }
    }

    /// Create a new SetEntityMotionPacket with tick (v662+)
    pub fn with_tick(runtime_entity_id: u64, motion: Vector3f, tick: u64) -> Self {
        Self {
            runtime_entity_id,
            motion,
            tick,
        }
    }
}

impl VersionedPacket for SetEntityMotionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned var long
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Motion as 3 little-endian floats
        buf.write_float_le(self.motion.x);
        buf.write_float_le(self.motion.y);
        buf.write_float_le(self.motion.z);

        // Tick field added in v662
        if version >= 662 {
            buf.write_unsigned_var_long(self.tick);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        let motion = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        // Tick field added in v662
        let tick = if version >= 662 {
            buf.read_unsigned_var_long()?
        } else {
            0
        };

        Ok(Self {
            runtime_entity_id,
            motion,
            tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_entity_motion_roundtrip_v291() {
        let original = SetEntityMotionPacket::new(
            12345,
            Vector3f::new(1.5, -0.5, 2.0),
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityMotionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.motion.x, 1.5);
        assert_eq!(decoded.motion.y, -0.5);
        assert_eq!(decoded.motion.z, 2.0);
        assert_eq!(decoded.tick, 0); // Not present in v291
    }

    #[test]
    fn test_set_entity_motion_roundtrip_v662() {
        let original = SetEntityMotionPacket::with_tick(
            99999,
            Vector3f::new(-1.0, 0.0, 1.0),
            1000,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 662).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityMotionPacket::deserialize(&mut read_buf, 662).unwrap();

        assert_eq!(decoded.runtime_entity_id, 99999);
        assert_eq!(decoded.motion.x, -1.0);
        assert_eq!(decoded.motion.y, 0.0);
        assert_eq!(decoded.motion.z, 1.0);
        assert_eq!(decoded.tick, 1000);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SetEntityMotionPacket::packet_id(), 40);
        assert_eq!(SetEntityMotionPacket::PACKET_ID, 40);
    }
}
