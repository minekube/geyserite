//! Move entity absolute packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MoveEntityAbsolutePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MoveEntityAbsolutePacket.java
//!
//! Packet ID: 18

use crate::packet::VersionedPacket;
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};
use bytes::{Buf, BufMut, Bytes, BytesMut};

/// Flag constants for move entity absolute packet
const FLAG_ON_GROUND: u8 = 0x1;
const FLAG_TELEPORTED: u8 = 0x2;
const FLAG_FORCE_MOVE: u8 = 0x4;
/// Added by `MoveEntityAbsoluteSerializer_v975`.
const FLAG_FORCE_COMPLETION: u8 = 0x8;

/// Packet ID: 18
///
/// Sent to update an entity's absolute position.
/// Unlike MoveEntityDeltaPacket, this sends the full coordinates.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MoveEntityAbsolutePacket.java
#[derive(Debug, Clone, Default)]
pub struct MoveEntityAbsolutePacket {
    /// The runtime entity ID
    pub runtime_entity_id: u64,

    /// The absolute position
    pub position: Vector3f,

    /// The rotation (pitch, yaw, roll) encoded as byte angles
    pub rotation: Vector3f,

    /// Whether the entity is on the ground
    pub on_ground: bool,

    /// Whether this is a teleport (instant move)
    pub teleported: bool,

    /// Whether to force the move (ignore client prediction)
    pub force_move: bool,

    /// Whether the client must complete this move (v975+).
    pub force_completion: bool,
}

impl MoveEntityAbsolutePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 18;

    /// Create a new MoveEntityAbsolutePacket
    pub fn new(runtime_entity_id: u64, position: Vector3f, rotation: Vector3f) -> Self {
        Self {
            runtime_entity_id,
            position,
            rotation,
            on_ground: false,
            teleported: false,
            force_move: false,
            force_completion: false,
        }
    }

    /// Create a teleport packet
    pub fn teleport(runtime_entity_id: u64, position: Vector3f, rotation: Vector3f) -> Self {
        Self {
            runtime_entity_id,
            position,
            rotation,
            on_ground: false,
            teleported: true,
            force_move: false,
            force_completion: false,
        }
    }
}

/// Convert angle to byte (0-255 represents 0-360 degrees)
fn angle_to_byte(angle: f32) -> u8 {
    ((angle / 360.0) * 256.0) as i32 as u8
}

/// Convert byte to angle (0-255 represents 0-360 degrees)
fn byte_to_angle(byte: u8) -> f32 {
    (byte as f32 / 256.0) * 360.0
}

impl VersionedPacket for MoveEntityAbsolutePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Flags
        let mut flags = 0u8;
        if self.on_ground {
            flags |= FLAG_ON_GROUND;
        }
        if self.teleported {
            flags |= FLAG_TELEPORTED;
        }
        if self.force_move {
            flags |= FLAG_FORCE_MOVE;
        }
        if version >= 975 && self.force_completion {
            flags |= FLAG_FORCE_COMPLETION;
        }
        buf.put_u8(flags);

        // Position as 3 little-endian floats
        buf.put_f32_le(self.position.x);
        buf.put_f32_le(self.position.y);
        buf.put_f32_le(self.position.z);

        // Rotation as 3 byte angles (pitch, yaw, roll)
        buf.put_u8(angle_to_byte(self.rotation.x));
        buf.put_u8(angle_to_byte(self.rotation.y));
        buf.put_u8(angle_to_byte(self.rotation.z));

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let flags = buf.get_u8();
        let on_ground = (flags & FLAG_ON_GROUND) != 0;
        let teleported = (flags & FLAG_TELEPORTED) != 0;
        let force_move = (flags & FLAG_FORCE_MOVE) != 0;
        let force_completion = version >= 975 && (flags & FLAG_FORCE_COMPLETION) != 0;

        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = Vector3f {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
            z: buf.get_f32_le(),
        };

        if buf.remaining() < 3 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let rotation = Vector3f {
            x: byte_to_angle(buf.get_u8()),
            y: byte_to_angle(buf.get_u8()),
            z: byte_to_angle(buf.get_u8()),
        };

        Ok(Self {
            runtime_entity_id,
            position,
            rotation,
            on_ground,
            teleported,
            force_move,
            force_completion,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_move_entity_absolute_roundtrip() {
        let original = MoveEntityAbsolutePacket {
            runtime_entity_id: 12345,
            position: Vector3f::new(100.5, 64.0, -200.25),
            rotation: Vector3f::new(0.0, 180.0, 0.0),
            on_ground: true,
            teleported: false,
            force_move: true,
            force_completion: false,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityAbsolutePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert!((decoded.position.x - 100.5).abs() < 0.01);
        assert!((decoded.position.y - 64.0).abs() < 0.01);
        assert!((decoded.position.z - (-200.25)).abs() < 0.01);
        // Rotation has some loss due to byte encoding
        assert!((decoded.rotation.y - 180.0).abs() < 2.0);
        assert!(decoded.on_ground);
        assert!(!decoded.teleported);
        assert!(decoded.force_move);
    }

    #[test]
    fn test_v975_force_completion_wire_boundary() {
        let packet = MoveEntityAbsolutePacket {
            force_completion: true,
            ..MoveEntityAbsolutePacket::default()
        };

        let mut pre_v975 = BytesMut::new();
        packet.serialize(&mut pre_v975, 944).unwrap();
        assert_eq!(pre_v975[1] & FLAG_FORCE_COMPLETION, 0);

        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_ne!(v975[1] & FLAG_FORCE_COMPLETION, 0);
        let decoded = MoveEntityAbsolutePacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert!(decoded.force_completion);
    }

    #[test]
    fn test_teleport() {
        let packet = MoveEntityAbsolutePacket::teleport(
            999,
            Vector3f::new(0.0, 100.0, 0.0),
            Vector3f::new(0.0, 90.0, 0.0),
        );
        assert_eq!(packet.runtime_entity_id, 999);
        assert!(packet.teleported);
        assert!(!packet.on_ground);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MoveEntityAbsolutePacket::packet_id(), 18);
        assert_eq!(MoveEntityAbsolutePacket::PACKET_ID, 18);
    }

    #[test]
    fn test_byte_angle_conversion() {
        // Test some key angles
        assert_eq!(angle_to_byte(0.0), 0);
        assert_eq!(angle_to_byte(90.0), 64);
        assert_eq!(angle_to_byte(180.0), 128);
        assert_eq!(angle_to_byte(270.0), 192);

        // Roundtrip
        for angle in [0.0, 45.0, 90.0, 135.0, 180.0, 270.0] {
            let byte = angle_to_byte(angle);
            let recovered = byte_to_angle(byte);
            assert!((recovered - angle).abs() < 2.0, "Failed for angle {angle}");
        }
    }
}
