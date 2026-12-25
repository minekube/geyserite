//! Level sound event packet
//!
//! Plays a sound event at a position in the world.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//!
//! Packet ID: 123 (varies by version, but current is 123)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{sound_events, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 123
///
/// Plays a sound event in the world. This is the main sound packet used
/// for most game sounds in modern protocol versions.
///
/// ## Version History
/// - v332: Base format (sound, position, extraData, identifier, babySound, relativeVolumeDisabled)
/// - v786: Added entityUniqueId field
/// - v975: Added optional fireAtPosition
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

    /// Optional fire origin appended by v975+.
    pub fire_at_position: Option<Vector3f>,
}

impl VersionedPacket for LevelSoundEventPacket {
    fn packet_id() -> u32 {
        123
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 1001 {
            buf.write_string(wire_name(self.sound)?);
        } else {
            buf.write_unsigned_var_int(numeric_id(self.sound, version)?);
        }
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

        if version >= 975 {
            buf.write_bool(self.fire_at_position.is_some());
            if let Some(position) = self.fire_at_position {
                buf.write_float_le(position.x);
                buf.write_float_le(position.y);
                buf.write_float_le(position.z);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let sound = if version >= 1001 {
            from_wire_name(&buf.read_string()?)?
        } else {
            from_numeric_id(buf.read_unsigned_var_int()?, version)
        };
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

        let fire_at_position = if version >= 975 && buf.read_bool()? {
            Some(Vector3f {
                x: buf.read_float_le()?,
                y: buf.read_float_le()?,
                z: buf.read_float_le()?,
            })
        } else {
            None
        };

        Ok(Self {
            sound,
            position,
            extra_data,
            identifier,
            baby_sound,
            relative_volume_disabled,
            entity_unique_id,
            fire_at_position,
        })
    }
}

/// What the versions after the one of [`sound_events`] added. Only the name is sent since version
/// 1001, so the ids are our own.
const NEWER_SOUNDS: [&str; 7] = [
    "ice_ball.break", "convert_to_frostbite", "convert_to_zombie", "crack", "ice_ball.throw",
    "record.flurry", "imitate.frostbite",
];
const FIRST_NEWER_SOUND: u32 = sound_events::UNDEFINED + 1;

/// `SoundEvent.UNDEFINED` is the last id of the versions before 1001. New sounds took its place.
fn undefined_id(version: i32) -> u32 {
    match version {
        975.. => 601,
        944.. => 599,
        _ => 597,
    }
}

fn numeric_id(sound: u32, version: i32) -> Result<u32, ProtocolError> {
    let undefined = undefined_id(version);
    match sound {
        sound_events::UNDEFINED => Ok(undefined),
        _ if sound < undefined => Ok(sound),
        _ => Err(ProtocolError::SerializeError(format!("sound event {sound} doesn't exist in version {version}"))),
    }
}

fn from_numeric_id(id: u32, version: i32) -> u32 {
    if id == undefined_id(version) { sound_events::UNDEFINED } else { id }
}

fn wire_name(id: u32) -> Result<&'static str, ProtocolError> {
    let newer = || NEWER_SOUNDS.get(id.checked_sub(FIRST_NEWER_SOUND)? as usize).copied();
    sound_events::wire_name(id)
        .or_else(newer)
        .ok_or_else(|| ProtocolError::SerializeError(format!("unknown sound event ID {id}")))
}

fn from_wire_name(name: &str) -> Result<u32, ProtocolError> {
    let newer = || Some(FIRST_NEWER_SOUND + NEWER_SOUNDS.iter().position(|newer| *newer == name)? as u32);
    sound_events::from_wire_name(name)
        .or_else(newer)
        .ok_or_else(|| ProtocolError::DeserializeError(format!("unknown sound event {name:?}")))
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

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn v975_appends_optional_fire_position() {
        let packet = LevelSoundEventPacket {
            fire_at_position: Some(Vector3f::new(1.25, -2.5, 3.75)),
            ..LevelSoundEventPacket::new(sound_events::FIRE, Vector3f::new(4.0, 5.0, 6.0))
        };

        let mut v944 = BytesMut::new();
        packet.serialize(&mut v944, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_eq!(v975.len(), v944.len() + 13);

        let decoded = LevelSoundEventPacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert_eq!(decoded.fire_at_position, packet.fire_at_position);
    }

    #[test]
    fn v1001_writes_the_sound_serialize_name() {
        let packet = LevelSoundEventPacket::new(
            sound_events::ABSORB_BLOCK,
            Vector3f::new(1.0, 2.0, 3.0),
        );
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();
        assert_eq!(bytes[0], "absorb_block".len() as u8);
        assert_eq!(&bytes[1..13], b"absorb_block");

        let decoded = LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded.sound, sound_events::ABSORB_BLOCK);
    }

    #[test]
    fn the_newer_sounds_have_names() {
        for name in NEWER_SOUNDS {
            let packet = LevelSoundEventPacket::new(from_wire_name(name).unwrap(), Vector3f::default());
            let mut bytes = BytesMut::new();
            packet.serialize(&mut bytes, 2168).unwrap();
            assert_eq!(bytes[1..=name.len()], *name.as_bytes());
            assert_eq!(LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 2168).unwrap().sound, packet.sound);
        }
    }

    #[test]
    fn v1001_undefined_name_resolves_to_the_current_type_map_entry() {
        let mut bytes = BytesMut::new();
        bytes.write_string("undefined");
        bytes.extend_from_slice(&[0; 12]); // position
        bytes.write_var_int(0); // extra data
        bytes.write_string(""); // identifier
        bytes.put_u8(0); // baby sound
        bytes.put_u8(0); // relative volume disabled
        bytes.put_i64_le(0); // entity unique ID
        bytes.put_u8(0); // no fire position

        let decoded = LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded.sound, sound_events::UNDEFINED);
    }
}
