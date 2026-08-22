//! Move entity delta packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MoveEntityDeltaPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MoveEntityDeltaPacket.java
//!
//! Packet ID: 111
//!
//! Sends delta (relative) movement updates for entities. More bandwidth-efficient
//! than absolute positioning for small movements.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Flags indicating which fields are present in the packet
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MoveEntityDeltaFlag {
    HasX = 0,
    HasY = 1,
    HasZ = 2,
    HasPitch = 3,
    HasYaw = 4,
    HasHeadYaw = 5,
    OnGround = 6,
    Teleporting = 7,
    ForceMoveLocalEntity = 8,
    /// Ported from: `MoveEntityDeltaPacket.Flag.FORCE_COMPLETION` - was missing entirely from
    /// this port; the packet's u16 flags bitmask (v388+) has room for it (bit 9), but pre-v2168
    /// serialization here never read/wrote it, so it was silently unrepresentable.
    ForceCompletion = 9,
}

impl MoveEntityDeltaFlag {
    /// All flags in order
    pub const ALL: &'static [MoveEntityDeltaFlag] = &[
        MoveEntityDeltaFlag::HasX,
        MoveEntityDeltaFlag::HasY,
        MoveEntityDeltaFlag::HasZ,
        MoveEntityDeltaFlag::HasPitch,
        MoveEntityDeltaFlag::HasYaw,
        MoveEntityDeltaFlag::HasHeadYaw,
        MoveEntityDeltaFlag::OnGround,
        MoveEntityDeltaFlag::Teleporting,
        MoveEntityDeltaFlag::ForceMoveLocalEntity,
        MoveEntityDeltaFlag::ForceCompletion,
    ];

    /// Get the bit position for this flag
    pub fn bit(&self) -> u16 {
        1 << (*self as u8)
    }
}

/// Packet ID: 111
///
/// Sends delta (relative) movement updates for entities.
///
/// ## Version History
/// - v291: Flags as u8, position uses VarInt deltas
/// - v388: Flags changed to u16 LE
/// - v419: Position (x/y/z) uses float instead of VarInt delta
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MoveEntityDeltaPacket.java
#[derive(Debug, Clone, Default)]
pub struct MoveEntityDeltaPacket {
    /// The runtime entity ID
    pub runtime_entity_id: u64,

    /// Active flags as a bitfield
    pub flags: u16,

    /// Delta X position (VarInt, v291-v418)
    pub delta_x: i32,
    /// Delta Y position (VarInt, v291-v418)
    pub delta_y: i32,
    /// Delta Z position (VarInt, v291-v418)
    pub delta_z: i32,

    /// Absolute X position (float, v419+)
    pub x: f32,
    /// Absolute Y position (float, v419+)
    pub y: f32,
    /// Absolute Z position (float, v419+)
    pub z: f32,

    /// Pitch rotation (byte angle)
    pub pitch: f32,
    /// Yaw rotation (byte angle)
    pub yaw: f32,
    /// Head yaw rotation (byte angle)
    pub head_yaw: f32,
}

impl MoveEntityDeltaPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 111;

    /// Create a new MoveEntityDeltaPacket
    pub fn new(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            ..Default::default()
        }
    }

    /// Check if a flag is set
    pub fn has_flag(&self, flag: MoveEntityDeltaFlag) -> bool {
        (self.flags & flag.bit()) != 0
    }

    /// Set a flag
    pub fn set_flag(&mut self, flag: MoveEntityDeltaFlag, value: bool) {
        if value {
            self.flags |= flag.bit();
        } else {
            self.flags &= !flag.bit();
        }
    }

    /// Set position delta (for v291-v418)
    pub fn with_delta_position(mut self, delta_x: i32, delta_y: i32, delta_z: i32) -> Self {
        if delta_x != 0 {
            self.set_flag(MoveEntityDeltaFlag::HasX, true);
            self.delta_x = delta_x;
        }
        if delta_y != 0 {
            self.set_flag(MoveEntityDeltaFlag::HasY, true);
            self.delta_y = delta_y;
        }
        if delta_z != 0 {
            self.set_flag(MoveEntityDeltaFlag::HasZ, true);
            self.delta_z = delta_z;
        }
        self
    }

    /// Set absolute position (for v419+)
    pub fn with_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.set_flag(MoveEntityDeltaFlag::HasX, true);
        self.set_flag(MoveEntityDeltaFlag::HasY, true);
        self.set_flag(MoveEntityDeltaFlag::HasZ, true);
        self.x = x;
        self.y = y;
        self.z = z;
        self
    }

    /// Set rotation
    pub fn with_rotation(mut self, pitch: f32, yaw: f32, head_yaw: f32) -> Self {
        if pitch != 0.0 {
            self.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            self.pitch = pitch;
        }
        if yaw != 0.0 {
            self.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            self.yaw = yaw;
        }
        if head_yaw != 0.0 {
            self.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            self.head_yaw = head_yaw;
        }
        self
    }

    /// Set on ground flag
    pub fn with_on_ground(mut self, on_ground: bool) -> Self {
        self.set_flag(MoveEntityDeltaFlag::OnGround, on_ground);
        self
    }

    /// Set teleporting flag
    pub fn with_teleporting(mut self, teleporting: bool) -> Self {
        self.set_flag(MoveEntityDeltaFlag::Teleporting, teleporting);
        self
    }

    /// Set force-move-local-entity flag
    pub fn with_force_move_local_entity(mut self, force_move_local_entity: bool) -> Self {
        self.set_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity, force_move_local_entity);
        self
    }

    /// Set force-completion flag
    pub fn with_force_completion(mut self, force_completion: bool) -> Self {
        self.set_flag(MoveEntityDeltaFlag::ForceCompletion, force_completion);
        self
    }
}

/// Convert angle (0-360) to byte (0-255)
fn angle_to_byte(angle: f32) -> u8 {
    ((angle / 360.0) * 256.0) as i32 as u8
}

/// Convert byte (0-255) to angle (0-360)
fn byte_to_angle(byte: u8) -> f32 {
    (byte as f32 / 256.0) * 360.0
}

impl VersionedPacket for MoveEntityDeltaPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // v2168 drops the u16 flags bitmask entirely: X/Y/Z/pitch/yaw/headYaw each become
        // their own bool-prefixed optional field, and onGround/forceMove/forceMoveLocalEntity/
        // forceCompletion become unconditional trailing booleans (previously bits 6-9 of the
        // same bitmask, with no value payload of their own).
        if version >= 2168 {
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasX));
            if self.has_flag(MoveEntityDeltaFlag::HasX) {
                buf.put_f32_le(self.x);
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasY));
            if self.has_flag(MoveEntityDeltaFlag::HasY) {
                buf.put_f32_le(self.y);
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasZ));
            if self.has_flag(MoveEntityDeltaFlag::HasZ) {
                buf.put_f32_le(self.z);
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasPitch));
            if self.has_flag(MoveEntityDeltaFlag::HasPitch) {
                buf.put_u8(angle_to_byte(self.pitch));
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasYaw));
            if self.has_flag(MoveEntityDeltaFlag::HasYaw) {
                buf.put_u8(angle_to_byte(self.yaw));
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::HasHeadYaw));
            if self.has_flag(MoveEntityDeltaFlag::HasHeadYaw) {
                buf.put_u8(angle_to_byte(self.head_yaw));
            }
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::OnGround));
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::Teleporting));
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity));
            buf.write_bool(self.has_flag(MoveEntityDeltaFlag::ForceCompletion));
            return Ok(());
        }

        // v388+ uses u16 flags, v291 uses u8
        if version >= 388 {
            buf.put_u16_le(self.flags);
        } else {
            buf.put_u8(self.flags as u8);
        }

        // Write position data based on flags
        if self.has_flag(MoveEntityDeltaFlag::HasX) {
            if version >= 419 {
                buf.put_f32_le(self.x);
            } else {
                buf.write_var_int(self.delta_x);
            }
        }

        if self.has_flag(MoveEntityDeltaFlag::HasY) {
            if version >= 419 {
                buf.put_f32_le(self.y);
            } else {
                buf.write_var_int(self.delta_y);
            }
        }

        if self.has_flag(MoveEntityDeltaFlag::HasZ) {
            if version >= 419 {
                buf.put_f32_le(self.z);
            } else {
                buf.write_var_int(self.delta_z);
            }
        }

        // Write rotation data as byte angles
        if self.has_flag(MoveEntityDeltaFlag::HasPitch) {
            buf.put_u8(angle_to_byte(self.pitch));
        }

        if self.has_flag(MoveEntityDeltaFlag::HasYaw) {
            buf.put_u8(angle_to_byte(self.yaw));
        }

        if self.has_flag(MoveEntityDeltaFlag::HasHeadYaw) {
            buf.put_u8(angle_to_byte(self.head_yaw));
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        if version >= 2168 {
            let mut packet = Self {
                runtime_entity_id,
                ..Default::default()
            };
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasX, true);
                packet.x = buf.read_float_le()?;
            }
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasY, true);
                packet.y = buf.read_float_le()?;
            }
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
                packet.z = buf.read_float_le()?;
            }
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
                packet.pitch = byte_to_angle(buf.read_u8()?);
            }
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
                packet.yaw = byte_to_angle(buf.read_u8()?);
            }
            if buf.read_bool()? {
                packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
                packet.head_yaw = byte_to_angle(buf.read_u8()?);
            }
            packet.set_flag(MoveEntityDeltaFlag::OnGround, buf.read_bool()?);
            packet.set_flag(MoveEntityDeltaFlag::Teleporting, buf.read_bool()?);
            packet.set_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity, buf.read_bool()?);
            packet.set_flag(MoveEntityDeltaFlag::ForceCompletion, buf.read_bool()?);
            return Ok(packet);
        }

        // v388+ uses u16 flags, v291 uses u8
        let flags = if version >= 388 {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u16_le()
        } else {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() as u16
        };

        let mut packet = Self {
            runtime_entity_id,
            flags,
            ..Default::default()
        };

        // Read position data based on flags
        if packet.has_flag(MoveEntityDeltaFlag::HasX) {
            if version >= 419 {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                packet.x = buf.get_f32_le();
            } else {
                packet.delta_x = buf.read_var_int()?;
            }
        }

        if packet.has_flag(MoveEntityDeltaFlag::HasY) {
            if version >= 419 {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                packet.y = buf.get_f32_le();
            } else {
                packet.delta_y = buf.read_var_int()?;
            }
        }

        if packet.has_flag(MoveEntityDeltaFlag::HasZ) {
            if version >= 419 {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                packet.z = buf.get_f32_le();
            } else {
                packet.delta_z = buf.read_var_int()?;
            }
        }

        // Read rotation data as byte angles
        if packet.has_flag(MoveEntityDeltaFlag::HasPitch) {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            packet.pitch = byte_to_angle(buf.get_u8());
        }

        if packet.has_flag(MoveEntityDeltaFlag::HasYaw) {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            packet.yaw = byte_to_angle(buf.get_u8());
        }

        if packet.has_flag(MoveEntityDeltaFlag::HasHeadYaw) {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            packet.head_yaw = byte_to_angle(buf.get_u8());
        }

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flag_operations() {
        let mut packet = MoveEntityDeltaPacket::new(123);

        assert!(!packet.has_flag(MoveEntityDeltaFlag::OnGround));
        packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        assert!(packet.has_flag(MoveEntityDeltaFlag::OnGround));
        packet.set_flag(MoveEntityDeltaFlag::OnGround, false);
        assert!(!packet.has_flag(MoveEntityDeltaFlag::OnGround));
    }

    #[test]
    fn test_roundtrip_v291_delta() {
        let original = MoveEntityDeltaPacket::new(12345)
            .with_delta_position(100, -50, 200)
            .with_rotation(45.0, 90.0, 0.0)
            .with_on_ground(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.delta_x, 100);
        assert_eq!(decoded.delta_y, -50);
        assert_eq!(decoded.delta_z, 200);
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasX));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasY));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasZ));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasPitch));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasYaw));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasHeadYaw));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::OnGround));
    }

    #[test]
    fn test_roundtrip_v388_u16_flags() {
        // v388+ uses u16 flags
        let mut original = MoveEntityDeltaPacket::new(9999);
        original.set_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity, true); // Flag 8, needs u16
        original.delta_x = 10;
        original.set_flag(MoveEntityDeltaFlag::HasX, true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.runtime_entity_id, 9999);
        assert!(decoded.has_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::HasX));
        assert_eq!(decoded.delta_x, 10);
    }

    #[test]
    fn test_roundtrip_v419_float_position() {
        // v419+ uses float position instead of VarInt delta
        let original = MoveEntityDeltaPacket::new(555)
            .with_position(100.5, 64.25, -200.75)
            .with_rotation(30.0, 60.0, 90.0);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 555);
        assert!((decoded.x - 100.5).abs() < 0.001);
        assert!((decoded.y - 64.25).abs() < 0.001);
        assert!((decoded.z - (-200.75)).abs() < 0.001);
    }

    #[test]
    fn test_minimal_packet() {
        // Packet with no position/rotation, just on_ground
        let original = MoveEntityDeltaPacket::new(1)
            .with_on_ground(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 1);
        assert!(decoded.has_flag(MoveEntityDeltaFlag::OnGround));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasX));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MoveEntityDeltaPacket::packet_id(), 111);
    }

    #[test]
    fn test_roundtrip_v2168_drops_bitmask_for_optional_fields() {
        let original = MoveEntityDeltaPacket::new(777)
            .with_position(12.5, 70.0, -30.25)
            .with_rotation(10.0, 20.0, 30.0)
            .with_on_ground(true)
            .with_teleporting(true)
            .with_force_move_local_entity(false)
            .with_force_completion(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.runtime_entity_id, 777);
        assert!((decoded.x - 12.5).abs() < 0.001);
        assert!((decoded.y - 70.0).abs() < 0.001);
        assert!((decoded.z - (-30.25)).abs() < 0.001);
        assert!(decoded.has_flag(MoveEntityDeltaFlag::OnGround));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::Teleporting));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::ForceMoveLocalEntity));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::ForceCompletion));
    }

    #[test]
    fn test_roundtrip_v2168_omits_absent_optional_fields() {
        let original = MoveEntityDeltaPacket::new(1).with_on_ground(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasX));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasY));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasZ));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::HasPitch));
        assert!(decoded.has_flag(MoveEntityDeltaFlag::OnGround));
        assert!(!decoded.has_flag(MoveEntityDeltaFlag::ForceCompletion));
    }

    #[test]
    fn test_force_completion_flag_survives_v388_bitmask() {
        // Regression check: FORCE_COMPLETION (ordinal 9) was missing from this port entirely
        // before the v2168 audit, so it was silently unrepresentable even at v388+ (u16 flags
        // has room for it).
        let original = MoveEntityDeltaPacket::new(42).with_force_completion(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MoveEntityDeltaPacket::deserialize(&mut read_buf, 388).unwrap();
        assert!(decoded.has_flag(MoveEntityDeltaFlag::ForceCompletion));
    }
}
