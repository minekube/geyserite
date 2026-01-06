//! Level sound event packet
//!
//! Plays a sound event at a position in the world.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//!
//! Packet ID: 123 (varies by version, but current is 123)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::play_sound::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 123
///
/// Plays a sound event in the world. This is the main sound packet used
/// for most game sounds in modern protocol versions.
///
/// ## Version History
/// - v332: Base format (sound, position, extraData, identifier, babySound, relativeVolumeDisabled)
/// - v786: Added entityUniqueId field
///
/// Note: LevelSoundEvent1Packet (ID: 24) and LevelSoundEvent2Packet (ID: 120)
/// are older versions used in earlier protocol versions.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct LevelSoundEventPacket {
    /// Sound event ID (see sound_events module for common values)
    pub sound: u32,

    /// Position where the sound plays
    pub position: Vector3f,

    /// Extra data for the sound (e.g., block runtime ID for block sounds)
    pub extra_data: i32,

    /// Entity/block identifier (e.g., "minecraft:stone")
    pub identifier: String,

    /// Whether this is a baby sound variant
    pub baby_sound: bool,

    /// Whether relative volume adjustment is disabled
    pub relative_volume_disabled: bool,

    /// Entity unique ID (v786+)
    pub entity_unique_id: i64,
}

impl BedrockPacket for LevelSoundEventPacket {
    fn packet_type(&self) -> BedrockPacketType {
        // Note: The actual packet type is LevelSoundEvent but we use a generic mapping
        // since there are multiple level sound event packet IDs
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for LevelSoundEventPacket {
    fn packet_id() -> u32 {
        123
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.sound);
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);
        buf.write_var_int(self.extra_data);
        buf.write_string(&self.identifier);
        buf.put_u8(if self.baby_sound { 1 } else { 0 });
        buf.put_u8(if self.relative_volume_disabled { 1 } else { 0 });

        // v786+: entityUniqueId
        if version >= 786 {
            buf.put_i64_le(self.entity_unique_id);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let sound = buf.read_unsigned_var_int()?;
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };
        let extra_data = buf.read_var_int()?;
        let identifier = buf.read_string()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let baby_sound = buf.get_u8() != 0;
        let relative_volume_disabled = buf.get_u8() != 0;

        // v786+: entityUniqueId
        let entity_unique_id = if version >= 786 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i64_le()
        } else {
            0
        };

        Ok(Self {
            sound,
            position,
            extra_data,
            identifier,
            baby_sound,
            relative_volume_disabled,
            entity_unique_id,
        })
    }
}

impl LevelSoundEventPacket {
    /// Create a new level sound event packet
    pub fn new(sound: u32, position: Vector3f) -> Self {
        Self {
            sound,
            position,
            ..Default::default()
        }
    }

    /// Create a sound event at a position
    pub fn at(sound: u32, x: f32, y: f32, z: f32) -> Self {
        Self::new(sound, Vector3f::new(x, y, z))
    }

    /// Set the extra data
    pub fn with_extra_data(mut self, extra_data: i32) -> Self {
        self.extra_data = extra_data;
        self
    }

    /// Set the identifier
    pub fn with_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = identifier.into();
        self
    }
}

/// Common sound event IDs
///
/// Based on org/cloudburstmc/protocol/bedrock/data/SoundEvent.java
/// Note: These are raw IDs as used in CloudburstMC TypeMap
pub mod sound_events {
    // Item/interaction sounds
    pub const ITEM_USE_ON: u32 = 0;
    pub const HIT: u32 = 1;
    pub const STEP: u32 = 2;
    pub const FLY: u32 = 3;
    pub const JUMP: u32 = 4;
    pub const BREAK: u32 = 5;
    pub const PLACE: u32 = 6;
    pub const HEAVY_STEP: u32 = 7;
    pub const GALLOP: u32 = 8;
    pub const FALL: u32 = 9;
    pub const AMBIENT: u32 = 10;
    pub const AMBIENT_BABY: u32 = 11;
    pub const AMBIENT_IN_WATER: u32 = 12;
    pub const BREATHE: u32 = 13;
    pub const DEATH: u32 = 14;
    pub const DEATH_IN_WATER: u32 = 15;
    pub const DEATH_TO_ZOMBIE: u32 = 16;
    pub const HURT: u32 = 17;
    pub const HURT_IN_WATER: u32 = 18;
    pub const MAD: u32 = 19;
    pub const BOOST: u32 = 20;
    pub const BOW: u32 = 21;
    pub const SQUISH_BIG: u32 = 22;
    pub const SQUISH_SMALL: u32 = 23;
    pub const FALL_BIG: u32 = 24;
    pub const FALL_SMALL: u32 = 25;
    pub const SPLASH: u32 = 26;
    pub const FIZZ: u32 = 27;
    pub const FLAP: u32 = 28;
    pub const SWIM: u32 = 29;
    pub const DRINK: u32 = 30;
    pub const EAT: u32 = 31;
    pub const TAKEOFF: u32 = 32;
    pub const SHAKE: u32 = 33;
    pub const PLOP: u32 = 34;
    pub const LAND: u32 = 35;
    pub const SADDLE: u32 = 36;
    pub const ARMOR: u32 = 37;
    pub const MOB_ARMOR_STAND_PLACE: u32 = 38;
    pub const ADD_CHEST: u32 = 39;
    pub const THROW: u32 = 40;
    pub const ATTACK: u32 = 41;
    pub const ATTACK_NODAMAGE: u32 = 42;
    pub const ATTACK_STRONG: u32 = 43;
    pub const WARN: u32 = 44;
    pub const SHEAR: u32 = 45;
    pub const MILK: u32 = 46;
    pub const THUNDER: u32 = 47;
    pub const EXPLODE: u32 = 48;
    pub const FIRE: u32 = 49;
    pub const IGNITE: u32 = 50;
    pub const FUSE: u32 = 51;
    pub const STARE: u32 = 52;
    pub const SPAWN: u32 = 53;
    pub const SHOOT: u32 = 54;
    pub const BREAK_BLOCK: u32 = 55;
    pub const LAUNCH: u32 = 56;
    pub const BLAST: u32 = 57;
    pub const LARGE_BLAST: u32 = 58;
    pub const TWINKLE: u32 = 59;
    pub const REMEDY: u32 = 60;
    pub const UNFECT: u32 = 61;
    pub const LEVELUP: u32 = 62;
    pub const BOW_HIT: u32 = 63;
    pub const BULLET_HIT: u32 = 64;
    pub const EXTINGUISH_FIRE: u32 = 65;
    pub const ITEM_FIZZ: u32 = 66;
    pub const CHEST_OPEN: u32 = 67;
    pub const CHEST_CLOSED: u32 = 68;
    pub const SHULKERBOX_OPEN: u32 = 69;
    pub const SHULKERBOX_CLOSED: u32 = 70;
    pub const ENDERCHEST_OPEN: u32 = 71;
    pub const ENDERCHEST_CLOSED: u32 = 72;
    pub const POWER_ON: u32 = 73;
    pub const POWER_OFF: u32 = 74;
    pub const ATTACH: u32 = 75;
    pub const DETACH: u32 = 76;
    pub const DENY: u32 = 77;
    pub const TRIPOD: u32 = 78;
    pub const POP: u32 = 79;
    pub const DROP_SLOT: u32 = 80;
    pub const NOTE: u32 = 81;
    pub const THORNS: u32 = 82;
    pub const PISTON_IN: u32 = 83;
    pub const PISTON_OUT: u32 = 84;
    pub const PORTAL: u32 = 85;
    pub const WATER: u32 = 86;
    pub const LAVA_POP: u32 = 87;
    pub const LAVA: u32 = 88;
    pub const BURP: u32 = 89;
    pub const BUCKET_FILL_WATER: u32 = 90;
    pub const BUCKET_FILL_LAVA: u32 = 91;
    pub const BUCKET_EMPTY_WATER: u32 = 92;
    pub const BUCKET_EMPTY_LAVA: u32 = 93;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_sound_event_roundtrip_v332() {
        let original = LevelSoundEventPacket::at(sound_events::CHEST_OPEN, 100.5, 64.0, -200.25)
            .with_identifier("minecraft:chest");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 332).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 332).unwrap();

        assert_eq!(decoded.sound, sound_events::CHEST_OPEN);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
        assert_eq!(decoded.identifier, "minecraft:chest");
        assert_eq!(decoded.entity_unique_id, 0); // Not present in v332
    }

    #[test]
    fn test_level_sound_event_roundtrip_v786() {
        let mut original =
            LevelSoundEventPacket::at(sound_events::EXPLODE, 0.0, 64.0, 0.0).with_extra_data(42);
        original.entity_unique_id = 12345;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 786).unwrap();

        assert_eq!(decoded.sound, sound_events::EXPLODE);
        assert_eq!(decoded.extra_data, 42);
        assert_eq!(decoded.entity_unique_id, 12345);
    }

    #[test]
    fn test_level_sound_event_with_baby() {
        let mut original = LevelSoundEventPacket::at(sound_events::AMBIENT, 10.0, 20.0, 30.0);
        original.baby_sound = true;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 400).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 400).unwrap();

        assert!(decoded.baby_sound);
    }
}
