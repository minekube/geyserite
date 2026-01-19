//! Movement effect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MovementEffectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MovementEffectPacket.java
//!
//! Packet ID: 316
//!
//! Applies movement effects like glide boost or dolphin boost to an entity.
//! Added in v748.

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Movement effect types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/MovementEffectType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum MovementEffectType {
    #[default]
    Invalid = -1,
    GlideBoost = 0,
    DolphinBoost = 1,
}

impl MovementEffectType {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::GlideBoost,
            1 => Self::DolphinBoost,
            _ => Self::Invalid,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Packet ID: 316
///
/// Applies movement effects like glide boost or dolphin boost to an entity.
///
/// ## Version History
/// - v748: Introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MovementEffectPacket.java
#[derive(Debug, Clone, Default)]
pub struct MovementEffectPacket {
    /// The runtime entity ID to apply the effect to
    pub entity_runtime_id: u64,
    /// The type of movement effect
    pub effect_type: MovementEffectType,
    /// Duration of the effect in ticks
    pub duration: u32,
    /// Current game tick
    pub tick: u64,
}

impl MovementEffectPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 316;

    /// Create a new MovementEffectPacket
    pub fn new(entity_runtime_id: u64, effect_type: MovementEffectType, duration: u32, tick: u64) -> Self {
        Self {
            entity_runtime_id,
            effect_type,
            duration,
            tick,
        }
    }

    /// Create a glide boost effect
    pub fn glide_boost(entity_runtime_id: u64, duration: u32, tick: u64) -> Self {
        Self::new(entity_runtime_id, MovementEffectType::GlideBoost, duration, tick)
    }

    /// Create a dolphin boost effect
    pub fn dolphin_boost(entity_runtime_id: u64, duration: u32, tick: u64) -> Self {
        Self::new(entity_runtime_id, MovementEffectType::DolphinBoost, duration, tick)
    }
}

impl VersionedPacket for MovementEffectPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.entity_runtime_id);
        buf.write_unsigned_var_int(self.effect_type.id() as u32);
        buf.write_unsigned_var_int(self.duration);
        buf.write_unsigned_var_long(self.tick);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let entity_runtime_id = buf.read_unsigned_var_long()?;
        let effect_type = MovementEffectType::from_id(buf.read_unsigned_var_int()? as i32);
        let duration = buf.read_unsigned_var_int()?;
        let tick = buf.read_unsigned_var_long()?;

        Ok(Self {
            entity_runtime_id,
            effect_type,
            duration,
            tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_glide_boost() {
        let original = MovementEffectPacket::glide_boost(12345, 100, 999);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovementEffectPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.entity_runtime_id, 12345);
        assert_eq!(decoded.effect_type, MovementEffectType::GlideBoost);
        assert_eq!(decoded.duration, 100);
        assert_eq!(decoded.tick, 999);
    }

    #[test]
    fn test_roundtrip_dolphin_boost() {
        let original = MovementEffectPacket::dolphin_boost(999, 60, 12345678);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MovementEffectPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.entity_runtime_id, 999);
        assert_eq!(decoded.effect_type, MovementEffectType::DolphinBoost);
        assert_eq!(decoded.duration, 60);
        assert_eq!(decoded.tick, 12345678);
    }

    #[test]
    fn test_effect_type_values() {
        assert_eq!(MovementEffectType::Invalid.id(), -1);
        assert_eq!(MovementEffectType::GlideBoost.id(), 0);
        assert_eq!(MovementEffectType::DolphinBoost.id(), 1);

        assert_eq!(MovementEffectType::from_id(0), MovementEffectType::GlideBoost);
        assert_eq!(MovementEffectType::from_id(1), MovementEffectType::DolphinBoost);
        assert_eq!(MovementEffectType::from_id(99), MovementEffectType::Invalid);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MovementEffectPacket::packet_id(), 316);
    }
}
