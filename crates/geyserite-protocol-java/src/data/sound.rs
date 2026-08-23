//! Sound data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/sound/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/sound

use bytes::{Buf, Bytes, BytesMut, BufMut};

use crate::error::Result;
use crate::data::builtin_sound_name;
use crate::packet::{read_string, read_varint, write_string, write_varint};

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
        let id = read_varint(buf)?;
        Self::from_id(id).ok_or_else(|| {
            crate::error::JavaProtocolError::Decoding(format!("Invalid sound category: {id}"))
        })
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
        let id = read_varint(buf)?;
        if id == 0 {
            // Custom sound
            let name = read_string(buf)?;
            let has_range = if buf.has_remaining() {
                buf.get_u8() != 0
            } else {
                false
            };
            let range = if has_range && buf.remaining() >= 4 {
                Some(buf.get_f32())
            } else {
                None
            };
            Ok(Sound::Custom { name, range })
        } else {
            // Builtin sound (id is 1-indexed, so subtract 1)
            Ok(Sound::Builtin(id - 1))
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
                if let Some(r) = range {
                    buf.put_u8(1);
                    buf.put_f32(*r);
                } else {
                    buf.put_u8(0);
                }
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
    fn custom_sounds_preserve_their_server_provided_key() {
        let sound = Sound::Custom {
            name: "example:custom_horn".to_string(),
            range: Some(48.0),
        };
        assert_eq!(sound.name(), "example:custom_horn");
        assert_eq!(sound.builtin_name(), None);
    }
}
