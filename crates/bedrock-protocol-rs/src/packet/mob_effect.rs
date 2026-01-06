//! Mob effect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
//!
//! Packet ID: 28

use bedrock_protocol_macros::BedrockPacket;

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
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEffectPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 28, internal = true)]
pub struct MobEffectPacket {
    /// Runtime entity ID to apply the effect to
    #[wire(unsigned_var_long)]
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
    /// @since v748
    #[since(748)]
    #[wire(unsigned_var_long)]
    pub tick: u64,

    /// Whether this is an ambient effect (from beacon, etc.)
    /// @since v898
    #[since(898)]
    pub ambient: bool,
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
    }

    #[test]
    fn test_mob_effect_roundtrip_v748() {
        let mut original = MobEffectPacket::add(12345, effects::REGENERATION, 2, false, 1200);
        original.tick = 98765;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEffectPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.effect_id, effects::REGENERATION);
        assert_eq!(decoded.tick, 98765);
    }

    #[test]
    fn test_mob_effect_roundtrip_v898() {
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
}
