//! SetScore packet for scoreboard score updates
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScorePacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/SetScoreSerializer_v291.java
//!
//! Packet ID: 108

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Action type for score updates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScoreAction {
    /// Set/update a score
    #[default]
    Set = 0,
    /// Remove a score
    Remove = 1,
}

impl ScoreAction {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => ScoreAction::Set,
            1 => ScoreAction::Remove,
            _ => ScoreAction::Set,
        }
    }
}

/// Type of scorer (who owns the score)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScorerType {
    /// Invalid scorer
    #[default]
    Invalid = 0,
    /// Player scorer
    Player = 1,
    /// Entity scorer
    Entity = 2,
    /// Fake scorer (custom name, not an entity)
    Fake = 3,
}

impl ScorerType {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => ScorerType::Invalid,
            1 => ScorerType::Player,
            2 => ScorerType::Entity,
            3 => ScorerType::Fake,
            _ => ScorerType::Invalid,
        }
    }
}

/// Score information for a single entry
#[derive(Debug, Clone, Default)]
pub struct ScoreInfo {
    /// Unique ID for this score entry
    pub scoreboard_id: i64,
    /// Objective this score belongs to
    pub objective_id: String,
    /// The score value
    pub score: i32,
    /// Type of scorer
    pub scorer_type: ScorerType,
    /// Entity ID (for Player/Entity types)
    pub entity_id: i64,
    /// Name (for Fake type)
    pub name: String,
}

impl ScoreInfo {
    /// Create a score info for removal (minimal data)
    pub fn for_removal(scoreboard_id: i64, objective_id: String, score: i32) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type: ScorerType::Invalid,
            entity_id: -1,
            name: String::new(),
        }
    }

    /// Create a score info for a fake scorer (custom name)
    pub fn for_fake(scoreboard_id: i64, objective_id: String, score: i32, name: String) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type: ScorerType::Fake,
            entity_id: -1,
            name,
        }
    }

    /// Create a score info for a player/entity
    pub fn for_entity(
        scoreboard_id: i64,
        objective_id: String,
        score: i32,
        scorer_type: ScorerType,
        entity_id: i64,
    ) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type,
            entity_id,
            name: String::new(),
        }
    }
}

/// SetScore packet - updates scoreboard scores
///
/// Packet ID: 108
#[derive(Debug, Clone, Default)]
pub struct SetScorePacket {
    /// Action type (set or remove)
    pub action: ScoreAction,
    /// Score entries
    pub infos: Vec<ScoreInfo>,
}

impl SetScorePacket {
    pub fn new(action: ScoreAction, infos: Vec<ScoreInfo>) -> Self {
        Self { action, infos }
    }

    /// Create a packet to set scores
    pub fn set(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Set,
            infos,
        }
    }

    /// Create a packet to remove scores
    pub fn remove(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Remove,
            infos,
        }
    }
}

impl BedrockPacket for SetScorePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::SetScore
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for SetScorePacket {
    fn packet_id() -> u32 {
        108
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Action type
        buf.put_u8(self.action as u8);

        // Array length as unsigned varint
        buf.write_unsigned_var_int(self.infos.len() as u32);

        // Score entries
        for info in &self.infos {
            // Scoreboard ID as signed varlong (zigzag)
            buf.write_var_long(info.scoreboard_id);
            // Objective ID as string
            buf.write_string(&info.objective_id);
            // Score as little-endian i32
            buf.put_i32_le(info.score);

            // Additional data only for SET action
            if self.action == ScoreAction::Set {
                buf.put_u8(info.scorer_type as u8);
                match info.scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        buf.write_var_long(info.entity_id);
                    }
                    ScorerType::Fake => {
                        buf.write_string(&info.name);
                    }
                    ScorerType::Invalid => {
                        // No additional data
                    }
                }
            }
        }

        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError>
    where
        Self: Sized,
    {
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }

        let action = ScoreAction::from_u8(buf.get_u8());

        let count = buf.read_unsigned_var_int()? as usize;
        let mut infos = Vec::with_capacity(count);

        for _ in 0..count {
            let scoreboard_id = buf.read_var_long()?;
            let objective_id = buf.read_string()?;

            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let score = buf.get_i32_le();

            let (scorer_type, entity_id, name) = if action == ScoreAction::Set {
                if !buf.has_remaining() {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let scorer_type = ScorerType::from_u8(buf.get_u8());

                match scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        let entity_id = buf.read_var_long()?;
                        (scorer_type, entity_id, String::new())
                    }
                    ScorerType::Fake => {
                        let name = buf.read_string()?;
                        (scorer_type, -1, name)
                    }
                    ScorerType::Invalid => (scorer_type, -1, String::new()),
                }
            } else {
                (ScorerType::Invalid, -1, String::new())
            };

            infos.push(ScoreInfo {
                scoreboard_id,
                objective_id,
                score,
                scorer_type,
                entity_id,
                name,
            });
        }

        Ok(Self { action, infos })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_score_roundtrip() {
        let packet = SetScorePacket::set(vec![
            ScoreInfo::for_fake(1, "test_obj".to_string(), 100, "Player1".to_string()),
            ScoreInfo::for_entity(2, "test_obj".to_string(), 50, ScorerType::Player, 12345),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 786).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 786).unwrap();

        assert_eq!(decoded.action, ScoreAction::Set);
        assert_eq!(decoded.infos.len(), 2);
        assert_eq!(decoded.infos[0].name, "Player1");
        assert_eq!(decoded.infos[1].entity_id, 12345);
    }

    #[test]
    fn test_remove_score_roundtrip() {
        let packet = SetScorePacket::remove(vec![
            ScoreInfo::for_removal(1, "test_obj".to_string(), 100),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 786).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 786).unwrap();

        assert_eq!(decoded.action, ScoreAction::Remove);
        assert_eq!(decoded.infos.len(), 1);
        assert_eq!(decoded.infos[0].scoreboard_id, 1);
    }
}
