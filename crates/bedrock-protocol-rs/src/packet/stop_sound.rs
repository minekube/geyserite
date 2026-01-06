//! Stop sound packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StopSoundPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StopSoundPacket.java
//!
//! Packet ID: 87

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 87
///
/// Sent by the server to stop a playing sound.
/// Can stop a specific sound by name or all sounds.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/StopSoundPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 87, internal = true)]
pub struct StopSoundPacket {
    /// The name of the sound to stop (e.g., "mob.zombie.say")
    pub sound_name: String,

    /// Whether to stop all sounds (ignores sound_name if true)
    pub stopping_all_sound: bool,

    /// Whether to stop legacy music
    /// Added in v712
    #[since(712)]
    pub stop_music_legacy: bool,
}

impl StopSoundPacket {
    /// Create a packet to stop a specific sound
    pub fn stop_sound(name: impl Into<String>) -> Self {
        Self {
            sound_name: name.into(),
            stopping_all_sound: false,
            stop_music_legacy: false,
        }
    }

    /// Create a packet to stop all sounds
    pub fn stop_all() -> Self {
        Self {
            sound_name: String::new(),
            stopping_all_sound: true,
            stop_music_legacy: false,
        }
    }

    /// Create a packet to stop all sounds and legacy music (v712+)
    pub fn stop_all_with_music() -> Self {
        Self {
            sound_name: String::new(),
            stopping_all_sound: true,
            stop_music_legacy: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip_v291() {
        let original = StopSoundPacket::stop_sound("mob.zombie.say");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StopSoundPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.sound_name, "mob.zombie.say");
        assert!(!decoded.stopping_all_sound);
        // stop_music_legacy should be default (false) for v291
        assert!(!decoded.stop_music_legacy);
    }

    #[test]
    fn test_roundtrip_v712() {
        let original = StopSoundPacket::stop_all_with_music();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StopSoundPacket::deserialize(&mut read_buf, 712).unwrap();

        assert!(decoded.stopping_all_sound);
        assert!(decoded.stop_music_legacy);
    }

    #[test]
    fn test_stop_all() {
        let original = StopSoundPacket::stop_all();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = StopSoundPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.stopping_all_sound);
    }
}
