//! Mob effect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
//!
//! Packet ID: 28
//!
//! Serialization versions:
//! - v291: Base format
//! - v662: Added tick field (little-endian i64)
//! - v748: Changed tick to unsigned var long
//! - v898: Added ambient field (boolean)

use std::any::Any;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Effect event type
///
/// Ported from: MobEffectPacket.Event enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MobEffectEvent {
    #[default]
    None = 0,
    /// Add a new effect to the entity
    Add = 1,
    /// Modify an existing effect
    Modify = 2,
    /// Remove an effect from the entity
    Remove = 3,
}

impl MobEffectEvent {
    /// Create from wire value
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Add),
            2 => Some(Self::Modify),
            3 => Some(Self::Remove),
            _ => None,
        }
    }
}

impl TryFrom<u8> for MobEffectEvent {
    type Error = crate::types::ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Add),
            2 => Ok(Self::Modify),
            3 => Ok(Self::Remove),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 28
///
/// Applies, modifies, or removes a mob effect (potion effect) from an entity.
///
/// Wire format changes by version:
/// - v291: Base format (no tick, no ambient)
/// - v662: Added tick as little-endian i64
/// - v748: Changed tick to unsigned var long
/// - v898: Added ambient field as boolean
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
#[derive(Debug, Clone, Default)]
pub struct MobEffectPacket {
    /// Runtime entity ID to apply the effect to
    pub runtime_entity_id: u64,

    /// Event type (add, modify, remove)
    pub event: MobEffectEvent,

    /// Effect ID (e.g., 1 = speed, 2 = slowness, etc.)
    pub effect_id: i32,

    /// Effect amplifier (level - 1, so 0 = level 1)
    pub amplifier: i32,

    /// Whether to show particles
    pub particles: bool,

    /// Duration in ticks
    pub duration: i32,

    /// Server tick when the effect was applied
    /// @since v662 (as little-endian i64)
    /// @since v748 (as unsigned var long)
    pub tick: u64,

    /// Whether this is an ambient effect (from beacon, etc.)
    /// @since v898
    pub ambient: bool,
}

impl BedrockPacket for MobEffectPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::MobEffect
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl MobEffectPacket {
    /// Create a new add effect packet
    pub fn add(
        runtime_entity_id: u64,
        effect_id: i32,
        amplifier: i32,
        particles: bool,
        duration: i32,
    ) -> Self {
        Self {
            runtime_entity_id,
            event: MobEffectEvent::Add,
            effect_id,
            amplifier,
            particles,
            duration,
            ..Default::default()
        }
    }

    /// Create a new remove effect packet
    pub fn remove(runtime_entity_id: u64, effect_id: i32) -> Self {
        Self {
            runtime_entity_id,
            event: MobEffectEvent::Remove,
            effect_id,
            ..Default::default()
        }
    }

    /// Create a new modify effect packet
    pub fn modify(
        runtime_entity_id: u64,
        effect_id: i32,
        amplifier: i32,
        particles: bool,
        duration: i32,
    ) -> Self {
        Self {
            runtime_entity_id,
            event: MobEffectEvent::Modify,
            effect_id,
            amplifier,
            particles,
            duration,
            ..Default::default()
        }
    }
}

impl VersionedPacket for MobEffectPacket {
    fn packet_id() -> u32 {
        28
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v291 base format
        buf.write_unsigned_var_long(self.runtime_entity_id);
        buf.put_u8(self.event as u8);
        buf.write_var_int(self.effect_id);
        buf.write_var_int(self.amplifier);
        buf.put_u8(if self.particles { 1 } else { 0 });
        buf.write_var_int(self.duration);

        // v662+: tick field
        if version >= 662 {
            if version >= 748 {
                // v748+: unsigned var long
                buf.write_unsigned_var_long(self.tick);
            } else {
                // v662-v747: little-endian i64
                buf.put_i64_le(self.tick as i64);
            }
        }

        // v898+: ambient field
        if version >= 898 {
            buf.put_u8(if self.ambient { 1 } else { 0 });
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // v291 base format
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let event_byte = buf.get_u8();
        let event = MobEffectEvent::try_from(event_byte)?;

        let effect_id = buf.read_var_int()?;
        let amplifier = buf.read_var_int()?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let particles = buf.get_u8() != 0;

        let duration = buf.read_var_int()?;

        // v662+: tick field
        let tick = if version >= 662 {
            if version >= 748 {
                // v748+: unsigned var long
                buf.read_unsigned_var_long()?
            } else {
                // v662-v747: little-endian i64
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.get_i64_le() as u64
            }
        } else {
            0
        };

        // v898+: ambient field
        let ambient = if version >= 898 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() != 0
        } else {
            false
        };

        Ok(Self {
            runtime_entity_id,
            event,
            effect_id,
            amplifier,
            particles,
            duration,
            tick,
            ambient,
        })
    }
}

/// Common effect IDs
pub mod effects {
    pub const SPEED: i32 = 1;
    pub const SLOWNESS: i32 = 2;
    pub const HASTE: i32 = 3;
    pub const MINING_FATIGUE: i32 = 4;
    pub const STRENGTH: i32 = 5;
    pub const INSTANT_HEALTH: i32 = 6;
    pub const INSTANT_DAMAGE: i32 = 7;
    pub const JUMP_BOOST: i32 = 8;
    pub const NAUSEA: i32 = 9;
    pub const REGENERATION: i32 = 10;
    pub const RESISTANCE: i32 = 11;
    pub const FIRE_RESISTANCE: i32 = 12;
    pub const WATER_BREATHING: i32 = 13;
    pub const INVISIBILITY: i32 = 14;
    pub const BLINDNESS: i32 = 15;
    pub const NIGHT_VISION: i32 = 16;
    pub const HUNGER: i32 = 17;
    pub const WEAKNESS: i32 = 18;
    pub const POISON: i32 = 19;
    pub const WITHER: i32 = 20;
    pub const HEALTH_BOOST: i32 = 21;
    pub const ABSORPTION: i32 = 22;
    pub const SATURATION: i32 = 23;
    pub const LEVITATION: i32 = 24;
    pub const FATAL_POISON: i32 = 25;
    pub const CONDUIT_POWER: i32 = 26;
    pub const SLOW_FALLING: i32 = 27;
    pub const BAD_OMEN: i32 = 28;
    pub const VILLAGE_HERO: i32 = 29;
    pub const DARKNESS: i32 = 30;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_mob_effect_roundtrip_v291() {
        let original = MobEffectPacket::add(12345, effects::SPEED, 1, true, 600);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEffectPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.event, MobEffectEvent::Add);
        assert_eq!(decoded.effect_id, effects::SPEED);
        assert_eq!(decoded.amplifier, 1);
        assert!(decoded.particles);
        assert_eq!(decoded.duration, 600);
        // tick should not be serialized in v291
        assert_eq!(decoded.tick, 0);
        assert!(!decoded.ambient);
    }

    #[test]
    fn test_mob_effect_roundtrip_v662() {
        // v662 introduced tick field as little-endian i64
        let mut original = MobEffectPacket::add(12345, effects::HASTE, 1, true, 1000);
        original.tick = 0x123456789ABCDEF0; // Large value to test i64 format

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 662).unwrap();

        // Verify the tick is written as little-endian i64 (8 bytes)
        // The buffer should have the tick as the last 8 bytes
        let buf_len = buf.len();
        assert!(buf_len >= 8);

        let mut read_buf = buf.freeze();
        let decoded = MobEffectPacket::deserialize(&mut read_buf, 662).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.effect_id, effects::HASTE);
        assert_eq!(decoded.tick, 0x123456789ABCDEF0);
        assert!(!decoded.ambient); // ambient not present in v662
    }

    #[test]
    fn test_mob_effect_roundtrip_v748() {
        // v748 changed tick to unsigned var long
        let mut original = MobEffectPacket::add(12345, effects::REGENERATION, 2, false, 1200);
        original.tick = 98765;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEffectPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.effect_id, effects::REGENERATION);
        assert_eq!(decoded.tick, 98765);
        assert!(!decoded.ambient); // ambient not present in v748
    }

    #[test]
    fn test_mob_effect_roundtrip_v898() {
        // v898 added ambient field
        let mut original = MobEffectPacket::add(12345, effects::CONDUIT_POWER, 0, true, 6000);
        original.tick = 12345678;
        original.ambient = true;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEffectPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.effect_id, effects::CONDUIT_POWER);
        assert_eq!(decoded.tick, 12345678);
        assert!(decoded.ambient);
    }

    #[test]
    fn test_mob_effect_tick_wire_format_v662_vs_v748() {
        // Verify that v662 and v748 use different wire formats for tick
        let mut packet = MobEffectPacket::add(1, effects::SPEED, 0, false, 100);
        packet.tick = 12345;

        // v662: tick as little-endian i64 (8 bytes fixed)
        let mut buf_662 = BytesMut::new();
        packet.serialize(&mut buf_662, 662).unwrap();

        // v748: tick as unsigned var long (variable length)
        let mut buf_748 = BytesMut::new();
        packet.serialize(&mut buf_748, 748).unwrap();

        // The buffers should have different lengths because:
        // - v662 uses fixed 8-byte little-endian i64
        // - v748 uses variable-length unsigned var long (12345 fits in 2 bytes)
        assert_ne!(buf_662.len(), buf_748.len());
        assert!(buf_662.len() > buf_748.len()); // LE i64 is larger than varint for small values
    }
}
