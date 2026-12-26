//! An entity moves, with only the values that changed
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MoveEntityDeltaPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MoveEntityDeltaPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::ProtocolResult;
use crate::wire::{Codec, VarUlong, Wire};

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
    ForceCompletion = 9,
}
use MoveEntityDeltaFlag::*;

impl MoveEntityDeltaFlag {
    pub fn bit(self) -> u16 {
        1 << self as u8
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveEntityDeltaPacket {
    pub runtime_entity_id: u64,
    /// The bits of [`MoveEntityDeltaFlag`]
    pub flags: u16,
    /// Whether it is there at once instead of moving there. Before 2168 this is [`Teleporting`].
    pub force_move: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub head_yaw: f32,
    /// Since 2193
    pub ticks: u64,
}

impl MoveEntityDeltaPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 111;

    pub fn new(runtime_entity_id: u64) -> Self {
        Self { runtime_entity_id, ..Default::default() }
    }

    pub fn has_flag(&self, flag: MoveEntityDeltaFlag) -> bool {
        self.flags & flag.bit() != 0
    }

    pub fn set_flag(&mut self, flag: MoveEntityDeltaFlag, value: bool) {
        if value {
            self.flags |= flag.bit();
        } else {
            self.flags &= !flag.bit();
        }
    }
}

fn angle_to_byte(angle: f32) -> u8 {
    ((angle / 360.0) * 256.0) as i32 as u8
}

fn byte_to_angle(byte: u8) -> f32 {
    (byte as f32 / 256.0) * 360.0
}

impl VersionedPacket for MoveEntityDeltaPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    /// Before 2168 all flags come first. Since then every value has its own in front, and the
    /// ones without a value come last.
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        VarUlong::write(&self.runtime_entity_id, buf, version)?;
        if version < 2168 {
            self.flags.write(buf, version)?;
        }
        for (flag, value) in [(HasX, self.x), (HasY, self.y), (HasZ, self.z)] {
            if version >= 2168 {
                self.has_flag(flag).write(buf, version)?;
            }
            if self.has_flag(flag) {
                value.write(buf, version)?;
            }
        }
        for (flag, angle) in [(HasPitch, self.pitch), (HasYaw, self.yaw), (HasHeadYaw, self.head_yaw)] {
            if version >= 2168 {
                self.has_flag(flag).write(buf, version)?;
            }
            if self.has_flag(flag) {
                angle_to_byte(angle).write(buf, version)?;
            }
        }
        if version >= 2168 {
            self.has_flag(OnGround).write(buf, version)?;
            self.force_move.write(buf, version)?;
            self.has_flag(ForceMoveLocalEntity).write(buf, version)?;
            self.has_flag(ForceCompletion).write(buf, version)?;
        }
        if version >= 2193 {
            VarUlong::write(&self.ticks, buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self::new(VarUlong::read(buf, version)?);
        if version < 2168 {
            packet.flags = Wire::read(buf, version)?;
        }
        let read_flag = |packet: &mut Self, buf: &mut Bytes, flag| {
            if version >= 2168 {
                packet.set_flag(flag, bool::read(buf, version)?);
            }
            ProtocolResult::Ok(packet.has_flag(flag))
        };
        let mut position = [0.0; 3];
        for (flag, value) in [HasX, HasY, HasZ].into_iter().zip(&mut position) {
            if read_flag(&mut packet, buf, flag)? {
                *value = f32::read(buf, version)?;
            }
        }
        let mut angles = [0.0; 3];
        for (flag, angle) in [HasPitch, HasYaw, HasHeadYaw].into_iter().zip(&mut angles) {
            if read_flag(&mut packet, buf, flag)? {
                *angle = byte_to_angle(u8::read(buf, version)?);
            }
        }
        if version >= 2168 {
            read_flag(&mut packet, buf, OnGround)?;
            packet.force_move = Wire::read(buf, version)?;
            read_flag(&mut packet, buf, ForceMoveLocalEntity)?;
            read_flag(&mut packet, buf, ForceCompletion)?;
        }
        [packet.x, packet.y, packet.z] = position;
        [packet.pitch, packet.yaw, packet.head_yaw] = angles;
        if version >= 2193 {
            packet.ticks = VarUlong::read(buf, version)?;
        }
        Ok(packet)
    }
}
