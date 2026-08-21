//! Client movement prediction state synchronization.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MovementPredictionSyncPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MovementPredictionSyncPacket.java

use std::any::Any;
use std::collections::HashSet;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{EntityFlag, ProtocolError, VarIntRead, VarIntWrite, Vector3f};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MovementPredictionSyncPacket {
    pub runtime_entity_id: u64,
    pub flags: HashSet<EntityFlag>,
    pub bounding_box: Vector3f,
    pub speed: f32,
    pub underwater_speed: f32,
    pub lava_speed: f32,
    pub jump_strength: f32,
    pub health: f32,
    pub hunger: f32,
    /// Deprecated values added in v975.
    pub unknown1: f32,
    pub unknown2: f32,
    pub unknown3: f32,
    /// Added in v786.
    pub flying: bool,
}

impl BedrockPacket for MovementPredictionSyncPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::MovementPredictionSync
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for MovementPredictionSyncPacket {
    fn packet_id() -> u32 {
        322
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        write_entity_flags(buf, &self.flags);
        write_vector3f(buf, self.bounding_box);
        for value in [
            self.speed,
            self.underwater_speed,
            self.lava_speed,
            self.jump_strength,
            self.health,
            self.hunger,
        ] {
            buf.put_f32_le(value);
        }
        if version >= 975 {
            buf.put_f32_le(self.unknown1);
            buf.put_f32_le(self.unknown2);
            buf.put_f32_le(self.unknown3);
        }
        buf.write_unsigned_var_long(self.runtime_entity_id);
        if version >= 786 {
            buf.write_bool(self.flying);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let flags = read_entity_flags(buf)?;
        let bounding_box = read_vector3f(buf)?;
        let speed = read_f32(buf)?;
        let underwater_speed = read_f32(buf)?;
        let lava_speed = read_f32(buf)?;
        let jump_strength = read_f32(buf)?;
        let health = read_f32(buf)?;
        let hunger = read_f32(buf)?;
        let (unknown1, unknown2, unknown3) = if version >= 975 {
            (read_f32(buf)?, read_f32(buf)?, read_f32(buf)?)
        } else {
            (0.0, 0.0, 0.0)
        };
        let runtime_entity_id = buf.read_unsigned_var_long()?;
        let flying = version >= 786 && buf.read_bool()?;
        Ok(Self {
            runtime_entity_id,
            flags,
            bounding_box,
            speed,
            underwater_speed,
            lava_speed,
            jump_strength,
            health,
            hunger,
            unknown1,
            unknown2,
            unknown3,
            flying,
        })
    }
}

fn write_entity_flags(buf: &mut BytesMut, flags: &HashSet<EntityFlag>) {
    let highest = flags
        .iter()
        .map(EntityFlag::bit_index)
        .max()
        .unwrap_or(0);
    let byte_count = highest as usize / 7 + 1;
    for byte_index in 0..byte_count {
        let base = byte_index as u32 * 7;
        let mut byte = 0u8;
        for bit in 0..7 {
            if flags.iter().any(|flag| flag.bit_index() == base + bit) {
                byte |= 1 << bit;
            }
        }
        if byte_index + 1 < byte_count {
            byte |= 0x80;
        }
        buf.put_u8(byte);
    }
}

fn read_entity_flags(buf: &mut Bytes) -> Result<HashSet<EntityFlag>, ProtocolError> {
    let mut flags = HashSet::new();
    let mut shift = 0u32;
    loop {
        if shift >= EntityFlag::COUNT {
            return Err(ProtocolError::VarIntTooLarge);
        }
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        let byte = buf.get_u8();
        for bit in 0..7 {
            if byte & (1 << bit) != 0 {
                let index = shift + bit;
                let flag = EntityFlag::from_bit_index(index).ok_or_else(|| {
                    ProtocolError::DeserializeError(format!(
                        "entity flag bit {index} has no enum value"
                    ))
                })?;
                flags.insert(flag);
            }
        }
        if byte & 0x80 == 0 {
            return Ok(flags);
        }
        shift += 7;
    }
}

fn write_vector3f(buf: &mut BytesMut, vector: Vector3f) {
    buf.put_f32_le(vector.x);
    buf.put_f32_le(vector.y);
    buf.put_f32_le(vector.z);
}

fn read_vector3f(buf: &mut Bytes) -> Result<Vector3f, ProtocolError> {
    Ok(Vector3f::new(
        read_f32(buf)?,
        read_f32(buf)?,
        read_f32(buf)?,
    ))
}

fn read_f32(buf: &mut Bytes) -> Result<f32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_f32_le())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> MovementPredictionSyncPacket {
        MovementPredictionSyncPacket {
            runtime_entity_id: 123,
            flags: HashSet::from([
                EntityFlag::OnFire,
                EntityFlag::NameplateDepthTested,
            ]),
            bounding_box: Vector3f::new(0.6, 1.8, 0.6),
            speed: 1.0,
            underwater_speed: 2.0,
            lava_speed: 3.0,
            jump_strength: 4.0,
            health: 5.0,
            hunger: 6.0,
            unknown1: 7.0,
            unknown2: 8.0,
            unknown3: 9.0,
            flying: true,
        }
    }

    #[test]
    fn v776_omits_flying_and_unknown_values() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 776).unwrap();
        let decoded = MovementPredictionSyncPacket::deserialize(&mut bytes.freeze(), 776).unwrap();
        assert_eq!(decoded.flying, false);
        assert_eq!(
            (decoded.unknown1, decoded.unknown2, decoded.unknown3),
            (0.0, 0.0, 0.0)
        );
        assert!(decoded.flags.contains(&EntityFlag::NameplateDepthTested));
    }

    #[test]
    fn v786_appends_flying() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 786).unwrap();
        let decoded = MovementPredictionSyncPacket::deserialize(&mut bytes.freeze(), 786).unwrap();
        assert!(decoded.flying);
        assert_eq!(decoded.unknown1, 0.0);
    }

    #[test]
    fn v975_inserts_three_values_before_entity_id() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();
        let decoded = MovementPredictionSyncPacket::deserialize(&mut bytes.freeze(), 975).unwrap();
        assert_eq!(decoded, packet);
    }
}
