//! Set score packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScorePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetScorePacket.java
//!
//! Packet ID: 108
//! Added in v291
//!
//! Updates scoreboard scores. Supports multiple entries in a single packet.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Score action type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScoreAction {
    /// Add or update scores
    #[default]
    Set = 0,
    /// Remove scores
    Remove = 1,
}

impl ScoreAction {
    fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Set,
            1 => Self::Remove,
            _ => Self::Set,
        }
    }
}

/// Scorer type - determines how the score entry is identified
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/ScoreInfo.ScorerType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScorerType {
    #[default]
    Invalid = 0,
    Player = 1,
    Entity = 2,
    Fake = 3,
}

impl ScorerType {
    fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Invalid,
            1 => Self::Player,
            2 => Self::Entity,
            3 => Self::Fake,
            _ => Self::Invalid,
        }
    }
}

/// Score entry information
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/ScoreInfo.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreInfo {
    /// Unique ID for this scoreboard entry
    pub scoreboard_id: i64,
    /// ID of the objective this score belongs to
    pub objective_id: String,
    /// The score value
    pub score: i32,
    /// Type of scorer (only used for SET action)
    pub scorer_type: ScorerType,
    /// Name for fake scorers (only for Fake type)
    pub name: Option<String>,
    /// Entity ID (only for Player or Entity type)
    pub entity_id: i64,
}

impl Default for ScoreInfo {
    fn default() -> Self {
        Self {
            scoreboard_id: 0,
            objective_id: String::new(),
            score: 0,
            scorer_type: ScorerType::Invalid,
            name: None,
            entity_id: -1,
        }
    }
}

impl ScoreInfo {
    /// Create a new score info for removal (minimal info needed)
    pub fn for_removal(scoreboard_id: i64, objective_id: impl Into<String>, score: i32) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Invalid,
            name: None,
            entity_id: -1,
        }
    }

    /// Create a new score info for a fake name
    pub fn for_fake(
        scoreboard_id: i64,
        objective_id: impl Into<String>,
        score: i32,
        name: impl Into<String>,
    ) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Fake,
            name: Some(name.into()),
            entity_id: -1,
        }
    }

    /// Create a new score info for a player
    pub fn for_player(
        scoreboard_id: i64,
        objective_id: impl Into<String>,
        score: i32,
        entity_id: i64,
    ) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Player,
            name: None,
            entity_id,
        }
    }

    /// Create a new score info for an entity
    pub fn for_entity(
        scoreboard_id: i64,
        objective_id: impl Into<String>,
        score: i32,
        entity_id: i64,
    ) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Entity,
            name: None,
            entity_id,
        }
    }
}

/// Packet ID: 108
///
/// Updates scoreboard scores.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScorePacket.java
#[derive(Debug, Clone, Default)]
pub struct SetScorePacket {
    /// Action to perform (set or remove)
    pub action: ScoreAction,
    /// Score entries to update
    pub infos: Vec<ScoreInfo>,
}

impl SetScorePacket {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a SET action packet with the given infos
    pub fn set(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Set,
            infos,
        }
    }

    /// Create a REMOVE action packet with the given infos
    pub fn remove(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Remove,
            infos,
        }
    }
}

impl VersionedPacket for SetScorePacket {
    fn packet_id() -> u32 {
        108
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Write action byte
        buf.put_u8(self.action as u8);

        // Write array length
        buf.write_unsigned_var_int(self.infos.len() as u32);

        // Write each score info
        for info in &self.infos {
            buf.write_var_long(info.scoreboard_id);
            buf.write_string(&info.objective_id);
            buf.put_i32_le(info.score);

            // Only write type and extra data for SET action
            if self.action == ScoreAction::Set {
                buf.put_u8(info.scorer_type as u8);
                match info.scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        buf.write_var_long(info.entity_id);
                    }
                    ScorerType::Fake => {
                        buf.write_string(info.name.as_deref().unwrap_or(""));
                    }
                    _ => {
                        return Err(ProtocolError::InvalidEnumValue(info.scorer_type as i32));
                    }
                }
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let action = ScoreAction::from_id(buf.get_u8());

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
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let scorer_type = ScorerType::from_id(buf.get_u8());
                match scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        let entity_id = buf.read_var_long()?;
                        (scorer_type, entity_id, None)
                    }
                    ScorerType::Fake => {
                        let name = buf.read_string()?;
                        (scorer_type, -1, Some(name))
                    }
                    _ => {
                        return Err(ProtocolError::InvalidEnumValue(scorer_type as i32));
                    }
                }
            } else {
                (ScorerType::Invalid, -1, None)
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
    fn test_set_score_set_fake_roundtrip() {
        let original = SetScorePacket::set(vec![
            ScoreInfo::for_fake(1, "test_obj", 100, "Player1"),
            ScoreInfo::for_fake(2, "test_obj", 50, "Player2"),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, ScoreAction::Set);
        assert_eq!(decoded.infos.len(), 2);
        assert_eq!(decoded.infos[0].scoreboard_id, 1);
        assert_eq!(decoded.infos[0].objective_id, "test_obj");
        assert_eq!(decoded.infos[0].score, 100);
        assert_eq!(decoded.infos[0].scorer_type, ScorerType::Fake);
        assert_eq!(decoded.infos[0].name, Some("Player1".to_string()));
    }

    #[test]
    fn test_set_score_set_player_roundtrip() {
        let original = SetScorePacket::set(vec![
            ScoreInfo::for_player(1, "kills", 10, 12345),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, ScoreAction::Set);
        assert_eq!(decoded.infos.len(), 1);
        assert_eq!(decoded.infos[0].scorer_type, ScorerType::Player);
        assert_eq!(decoded.infos[0].entity_id, 12345);
    }

    #[test]
    fn test_set_score_remove_roundtrip() {
        let original = SetScorePacket::remove(vec![
            ScoreInfo::for_removal(1, "test_obj", 0),
            ScoreInfo::for_removal(2, "test_obj", 0),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, ScoreAction::Remove);
        assert_eq!(decoded.infos.len(), 2);
        // For REMOVE, scorer_type is not serialized, so it defaults to Invalid
        assert_eq!(decoded.infos[0].scorer_type, ScorerType::Invalid);
    }
}
