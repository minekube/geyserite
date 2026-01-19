//! Set difficulty packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDifficultyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetDifficultyPacket.java
//!
//! Packet ID: 60

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Game difficulty levels
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Difficulty {
    /// Peaceful - no hostile mobs spawn
    Peaceful = 0,
    /// Easy - hostile mobs deal less damage
    Easy = 1,
    /// Normal - default difficulty
    #[default]
    Normal = 2,
    /// Hard - hostile mobs deal more damage
    Hard = 3,
}

impl From<u32> for Difficulty {
    fn from(value: u32) -> Self {
        match value {
            0 => Difficulty::Peaceful,
            1 => Difficulty::Easy,
            2 => Difficulty::Normal,
            3 => Difficulty::Hard,
            _ => Difficulty::Normal, // Default for unknown values
        }
    }
}

impl From<Difficulty> for u32 {
    fn from(value: Difficulty) -> Self {
        value as u32
    }
}

/// Packet ID: 60
///
/// Sent by the server to set the world difficulty.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDifficultyPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetDifficultyPacket {
    /// The difficulty level (0-3)
    pub difficulty: Difficulty,
}

impl SetDifficultyPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 60;

    /// Create a new SetDifficultyPacket
    pub fn new(difficulty: Difficulty) -> Self {
        Self { difficulty }
    }

    /// Create packet from raw difficulty value
    pub fn from_value(value: u32) -> Self {
        Self {
            difficulty: Difficulty::from(value),
        }
    }
}

impl BedrockPacket for SetDifficultyPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::SetDifficulty
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for SetDifficultyPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Difficulty is written as unsigned VarInt
        buf.write_unsigned_var_int(self.difficulty as u32);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Difficulty is read as unsigned VarInt
        let difficulty = buf.read_unsigned_var_int()?;
        Ok(Self {
            difficulty: Difficulty::from(difficulty),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        for diff in [
            Difficulty::Peaceful,
            Difficulty::Easy,
            Difficulty::Normal,
            Difficulty::Hard,
        ] {
            let original = SetDifficultyPacket::new(diff);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 291).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = SetDifficultyPacket::deserialize(&mut read_buf, 291).unwrap();

            assert_eq!(decoded.difficulty, diff);
        }
    }

    #[test]
    fn test_wire_format() {
        // Verify unsigned VarInt encoding (not zigzag)
        let packet = SetDifficultyPacket::new(Difficulty::Hard); // value 3

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        // Unsigned VarInt 3 = 0x03 (not zigzag 0x06)
        assert_eq!(buf.as_ref(), &[0x03]);
    }
}
