//! Sound data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/sound/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/sound

use bytes::{Buf, Bytes, BytesMut, BufMut};

use crate::error::{JavaProtocolError, Result};
use crate::data::builtin_sound_name;
use crate::packet::{
    read_enum, read_nullable, read_string, read_varint, write_nullable, write_string, write_varint,
};

/// Sound category for volume control
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/sound/SoundCategory.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundCategory {
    Master = 0,
    Music = 1,
    Record = 2,
    Weather = 3,
    Block = 4,
    Hostile = 5,
    Neutral = 6,
    Player = 7,
    Ambient = 8,
    Voice = 9,
    UI = 10,
}

impl SoundCategory {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Master),
            1 => Some(Self::Music),
            2 => Some(Self::Record),
            3 => Some(Self::Weather),
            4 => Some(Self::Block),
            5 => Some(Self::Hostile),
            6 => Some(Self::Neutral),
            7 => Some(Self::Player),
            8 => Some(Self::Ambient),
            9 => Some(Self::Voice),
            10 => Some(Self::UI),
            _ => None,
        }
    }

    pub fn read(buf: &mut Bytes) -> Result<Self> {
        read_enum(buf, "sound category", Self::from_id)
    }

    pub fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

/// Sound - can be either a builtin sound or a custom sound
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/sound/Sound.java
#[derive(Debug, Clone, PartialEq)]
pub enum Sound {
    /// Builtin sound referenced by ID
    Builtin(i32),
    /// Custom sound with name and properties
    Custom {
        name: String,
        range: Option<f32>,
    },
}

impl Sound {
    /// Get the sound name/identifier
    pub fn name(&self) -> String {
        match self {
            Sound::Builtin(id) => builtin_sound_name(*id)
                .map(str::to_owned)
                // Invalid ids cannot be constructed by MCProtocolLib's enum,
                // but retain a diagnosable name if a malformed server packet
                // reaches this safer Rust representation.
                .unwrap_or_else(|| format!("builtin:{id}")),
            Sound::Custom { name, .. } => name.clone(),
        }
    }

    /// Check if this is a builtin sound
    pub fn is_builtin(&self) -> bool {
        matches!(self, Sound::Builtin(_))
    }

    /// Returns the actual MCProtocolLib registry key for a built-in sound.
    /// Custom sounds and invalid built-in IDs have no registered key.
    pub fn builtin_name(&self) -> Option<&'static str> {
        match self {
            Self::Builtin(id) => builtin_sound_name(*id),
            Self::Custom { .. } => None,
        }
    }

    /// Read a sound from the buffer
    ///
    /// Format: VarInt id
    /// - If id == 0: Custom sound follows (identifier + optional fixed range)
    /// - If id > 0: Builtin sound with id-1 as the sound ID
    pub fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => Ok(Sound::Custom {
                name: read_string(buf)?,
                range: read_nullable(buf, |buf| Ok(buf.try_get_f32()?))?,
            }),
            id if builtin_sound_name(id - 1).is_some() => Ok(Sound::Builtin(id - 1)),
            id => Err(JavaProtocolError::Decoding(format!("Unknown sound {}", id - 1))),
        }
    }

    /// Write a sound to the buffer
    pub fn write(&self, buf: &mut BytesMut) {
        match self {
            Sound::Builtin(id) => {
                write_varint(buf, *id + 1);
            }
            Sound::Custom { name, range } => {
                write_varint(buf, 0);
                write_string(buf, name);
                write_nullable(buf, *range, |buf, range| buf.put_f32(range));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_sound_name_uses_the_pinned_registry_ordinal() {
        assert_eq!(Sound::Builtin(0).name(), "entity.allay.ambient_with_item");
        assert_eq!(Sound::Builtin(699).builtin_name(), Some("entity.generic.explode"));
        assert_eq!(Sound::Builtin(1968).builtin_name(), None);
    }

    #[test]
    fn sounds_are_read_as_java_writes_them() {
        let read = |bytes: &[u8]| Sound::read(&mut Bytes::copy_from_slice(bytes));
        assert_eq!(read(&[1]).unwrap(), Sound::Builtin(0));
        let custom = |range| Sound::Custom { name: "a:b".to_string(), range };
        assert_eq!(read(b"\0\x03a:b\0").unwrap(), custom(None));
        assert_eq!(read(b"\0\x03a:b\x01\x41\0\0\0").unwrap(), custom(Some(8.0)));
        assert!(read(b"\0\x03a:b").is_err(), "whether there is a range is missing");
        assert!(read(b"\0\x03a:b\x01\x41").is_err(), "the range is cut off");
        assert!(read(&[0xB1, 0x0F]).is_err(), "1968 is no sound");
        assert!(SoundCategory::read(&mut Bytes::from_static(&[11])).is_err());
    }

    #[test]
    fn custom_sounds_preserve_their_server_provided_key() {
        let sound = Sound::Custom {
            name: "example:custom_horn".to_string(),
            range: Some(48.0),
        };
        assert_eq!(sound.name(), "example:custom_horn");
        assert_eq!(sound.builtin_name(), None);
    }
}
