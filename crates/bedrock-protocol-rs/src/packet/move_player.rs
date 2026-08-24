//! Move player packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MovePlayerPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MovePlayerPacket.java
//!
//! Packet ID: 19

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Move mode for player movement
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MoveMode {
    /// Normal movement (walking, flying, etc.)
    #[default]
    Normal = 0,
    /// Respawn movement
    Respawn = 1,
    /// Teleport (includes cause and entity type)
    Teleport = 2,
    /// Head rotation only
    HeadRotation = 3,
}

impl MoveMode {
    /// Convert from u8
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Normal,
            1 => Self::Respawn,
            2 => Self::Teleport,
            3 => Self::HeadRotation,
            _ => Self::Normal,
        }
    }
}

/// Teleportation cause
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum TeleportationCause {
    #[default]
    Unknown = 0,
    Projectile = 1,
    ChorusFruit = 2,
    Command = 3,
    Behavior = 4,
}

impl TeleportationCause {
    /// Convert from i32
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Unknown,
            1 => Self::Projectile,
            2 => Self::ChorusFruit,
            3 => Self::Command,
            4 => Self::Behavior,
            _ => Self::Unknown,
        }
    }
}

/// Packet ID: 19
///
/// Sent to update a player's position and rotation.
/// Unlike MoveEntityAbsolutePacket, this is specifically for players
/// and includes additional information like riding state.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MovePlayerPacket.java
#[derive(Debug, Clone, Default)]
pub struct MovePlayerPacket {
    /// The runtime entity ID of the player
    pub runtime_entity_id: u64,

    /// The absolute position
    pub position: Vector3f,

    /// The rotation (pitch, yaw, head yaw)
    pub rotation: Vector3f,

    /// The movement mode
    pub mode: MoveMode,

    /// Whether the player is on the ground
    pub on_ground: bool,

    /// If riding, the runtime entity ID of the vehicle
    pub riding_runtime_entity_id: u64,

    /// The cause of teleportation (only used when mode is Teleport)
    pub teleportation_cause: TeleportationCause,

    /// The entity type for teleportation (only used when mode is Teleport)
    pub entity_type: i32,

    /// The server tick when this move occurred (v419+)
    pub tick: u64,
}

impl MovePlayerPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 19;

    /// Create a new MovePlayerPacket
    pub fn new(runtime_entity_id: u64, position: Vector3f, rotation: Vector3f) -> Self {
        Self {
            runtime_entity_id,
            position,
            rotation,
            mode: MoveMode::Normal,
            on_ground: false,
            riding_runtime_entity_id: 0,
            teleportation_cause: TeleportationCause::Unknown,
            entity_type: 0,
            tick: 0,
        }
    }

    /// Create a teleport packet
    pub fn teleport(
        runtime_entity_id: u64,
        position: Vector3f,
        rotation: Vector3f,
        cause: TeleportationCause,
    ) -> Self {
        Self {
            runtime_entity_id,
            position,
            rotation,
            mode: MoveMode::Teleport,
            on_ground: false,
            riding_runtime_entity_id: 0,
            teleportation_cause: cause,
            entity_type: 0,
            tick: 0,
        }
    }
}

impl VersionedPacket for MovePlayerPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Position as 3 little-endian floats
        buf.put_f32_le(self.position.x);
        buf.put_f32_le(self.position.y);
        buf.put_f32_le(self.position.z);

        // Rotation as 3 little-endian floats (pitch, yaw, head yaw)
        buf.put_f32_le(self.rotation.x);
        buf.put_f32_le(self.rotation.y);
        buf.put_f32_le(self.rotation.z);

        // Mode as u8
        buf.put_u8(self.mode as u8);

        // On ground as bool
        buf.put_u8(if self.on_ground { 1 } else { 0 });

        // Riding runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.riding_runtime_entity_id);

        // Teleport-specific fields. v2168 (MovePlayerSerializer_v2168.serialize) wraps this in
        // `helper.writeOptional(pk -> mode == TELEPORT, ...)`, which - unlike v291's plain
        // `if (mode == TELEPORT)` with no marker at all - always writes a presence bool first,
        // even for non-teleport moves (the overwhelming majority of MovePlayer packets), before
        // conditionally writing the two ints. Omitting that bool desynced every field after it.
        if version >= 2168 {
            let is_teleport = self.mode == MoveMode::Teleport;
            buf.write_bool(is_teleport);
            if is_teleport {
                buf.put_i32_le(self.teleportation_cause as i32);
                buf.put_i32_le(self.entity_type);
            }
        } else if self.mode == MoveMode::Teleport {
            buf.put_i32_le(self.teleportation_cause as i32);
            buf.put_i32_le(self.entity_type);
        }

        // Tick field added in v419
        if version >= 419 {
            buf.write_unsigned_var_long(self.tick);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        if buf.remaining() < 24 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = Vector3f {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
            z: buf.get_f32_le(),
        };

        let rotation = Vector3f {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
            z: buf.get_f32_le(),
        };

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mode = MoveMode::from_u8(buf.get_u8());
        let on_ground = buf.get_u8() != 0;

        let riding_runtime_entity_id = buf.read_unsigned_var_long()?;

        // Teleport-specific fields - see the matching comment in `serialize`.
        let (teleportation_cause, entity_type) = if version >= 2168 {
            if buf.read_bool()? {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                (
                    TeleportationCause::from_i32(buf.get_i32_le()),
                    buf.get_i32_le(),
                )
            } else {
                (TeleportationCause::Unknown, 0)
            }
        } else if mode == MoveMode::Teleport {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            (
                TeleportationCause::from_i32(buf.get_i32_le()),
                buf.get_i32_le(),
            )
        } else {
            (TeleportationCause::Unknown, 0)
        };

        // Tick field added in v419
        let tick = if version >= 419 {
            buf.read_unsigned_var_long()?
        } else {
            0
        };

        Ok(Self {
            runtime_entity_id,
            position,
            rotation,
            mode,
            on_ground,
            riding_runtime_entity_id,
            teleportation_cause,
            entity_type,
            tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_move_player_roundtrip_v291() {
        let original = MovePlayerPacket {
            runtime_entity_id: 12345,
            position: Vector3f::new(100.5, 64.0, -200.25),
            rotation: Vector3f::new(0.0, 180.0, 45.0),
            mode: MoveMode::Normal,
            on_ground: true,
            riding_runtime_entity_id: 0,
            teleportation_cause: TeleportationCause::Unknown,
            entity_type: 0,
            tick: 0,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert!((decoded.position.x - 100.5).abs() < 0.01);
        assert!((decoded.rotation.y - 180.0).abs() < 0.01);
        assert_eq!(decoded.mode, MoveMode::Normal);
        assert!(decoded.on_ground);
        assert_eq!(decoded.tick, 0); // Not in v291
    }

    #[test]
    fn test_move_player_roundtrip_v419() {
        let original = MovePlayerPacket {
            runtime_entity_id: 99999,
            position: Vector3f::new(0.0, 100.0, 0.0),
            rotation: Vector3f::new(0.0, 0.0, 0.0),
            mode: MoveMode::Respawn,
            on_ground: false,
            riding_runtime_entity_id: 0,
            teleportation_cause: TeleportationCause::Unknown,
            entity_type: 0,
            tick: 12345,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 99999);
        assert_eq!(decoded.mode, MoveMode::Respawn);
        assert_eq!(decoded.tick, 12345);
    }

    #[test]
    fn test_teleport_roundtrip() {
        let original = MovePlayerPacket::teleport(
            1,
            Vector3f::new(100.0, 65.0, 200.0),
            Vector3f::new(0.0, 90.0, 0.0),
            TeleportationCause::Command,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.mode, MoveMode::Teleport);
        assert_eq!(decoded.teleportation_cause, TeleportationCause::Command);
    }

    #[test]
    fn test_v2168_non_teleport_writes_a_false_presence_bool_not_nothing() {
        // Regression test: MovePlayerSerializer_v2168.serialize always writes a presence bool
        // for the teleport fields (`helper.writeOptional`), even for the overwhelmingly common
        // non-teleport case, unlike v291..v2167 which write nothing at all when not teleporting.
        // A real client desynced on the very next MovePlayer packet whenever this bool was
        // omitted.
        let packet = MovePlayerPacket::new(1, Vector3f::new(1.0, 2.0, 3.0), Vector3f::default());
        assert_eq!(packet.mode, MoveMode::Normal);

        let mut v2167 = BytesMut::new();
        packet.serialize(&mut v2167, 2167).unwrap();
        let mut v2168 = BytesMut::new();
        packet.serialize(&mut v2168, 2168).unwrap();
        assert_eq!(
            v2168.len(),
            v2167.len() + 1,
            "v2168 must write exactly one extra byte (the false presence bool) versus v2167 \
             for a non-teleport move"
        );

        let mut read_buf = v2168.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty(), "trailing bytes left after decode");
        assert_eq!(decoded.mode, MoveMode::Normal);
    }

    #[test]
    fn test_v2168_teleport_roundtrip() {
        let original = MovePlayerPacket::teleport(
            1,
            Vector3f::new(100.0, 65.0, 200.0),
            Vector3f::new(0.0, 90.0, 0.0),
            TeleportationCause::Command,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty(), "trailing bytes left after decode");

        assert_eq!(decoded.mode, MoveMode::Teleport);
        assert_eq!(decoded.teleportation_cause, TeleportationCause::Command);
    }

    #[test]
    fn test_riding() {
        let mut packet = MovePlayerPacket::new(
            1,
            Vector3f::new(0.0, 64.0, 0.0),
            Vector3f::new(0.0, 0.0, 0.0),
        );
        packet.riding_runtime_entity_id = 42;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovePlayerPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.riding_runtime_entity_id, 42);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MovePlayerPacket::packet_id(), 19);
        assert_eq!(MovePlayerPacket::PACKET_ID, 19);
    }
}
