//! Scoreboard data types
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/ScoreInfo.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/ScoreInfo.java

/// Type of scorer for a score entry
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum ScorerType {
    /// Invalid scorer
    #[default]
    Invalid = 0,
    /// Player scorer
    Player = 1,
    /// Entity scorer (non-player)
    Entity = 2,
    /// Fake scorer (custom name, no entity)
    Fake = 3,
}

impl ScorerType {
    /// Create from numeric ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(ScorerType::Invalid),
            1 => Some(ScorerType::Player),
            2 => Some(ScorerType::Entity),
            3 => Some(ScorerType::Fake),
            _ => None,
        }
    }

    /// Get the numeric ID
    pub fn id(&self) -> u8 {
        *self as u8
    }
}

impl TryFrom<u8> for ScorerType {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_id(value).ok_or(())
    }
}

impl From<ScorerType> for u8 {
    fn from(value: ScorerType) -> Self {
        value.id()
    }
}

/// Score information for a scoreboard entry
///
/// Used in SetScorePacket to add/update/remove scores.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoreInfo {
    /// Unique ID for this score entry on the scoreboard
    pub scoreboard_id: i64,
    /// The objective this score belongs to
    pub objective_id: String,
    /// The score value
    pub score: i32,
    /// Type of scorer (player, entity, or fake)
    pub scorer_type: ScorerType,
    /// Custom name for fake scorers
    pub name: Option<String>,
    /// Runtime entity ID for player/entity scorers
    pub entity_id: i64,
}

impl ScoreInfo {
    /// Create an invalid/basic score entry
    pub fn new(scoreboard_id: i64, objective_id: impl Into<String>, score: i32) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Invalid,
            name: None,
            entity_id: -1,
        }
    }

    /// Create a fake score entry with a custom name
    pub fn fake(scoreboard_id: i64, objective_id: impl Into<String>, score: i32, name: impl Into<String>) -> Self {
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type: ScorerType::Fake,
            name: Some(name.into()),
            entity_id: -1,
        }
    }

    /// Create a player/entity score entry
    pub fn entity(
        scoreboard_id: i64,
        objective_id: impl Into<String>,
        score: i32,
        scorer_type: ScorerType,
        entity_id: i64,
    ) -> Self {
        assert!(
            scorer_type == ScorerType::Player || scorer_type == ScorerType::Entity,
            "Must be player or entity"
        );
        Self {
            scoreboard_id,
            objective_id: objective_id.into(),
            score,
            scorer_type,
            name: None,
            entity_id,
        }
    }

    /// Check if this is a fake scorer
    pub fn is_fake(&self) -> bool {
        self.scorer_type == ScorerType::Fake
    }

    /// Check if this is a player scorer
    pub fn is_player(&self) -> bool {
        self.scorer_type == ScorerType::Player
    }

    /// Check if this is an entity scorer
    pub fn is_entity(&self) -> bool {
        self.scorer_type == ScorerType::Entity
    }
}

impl Default for ScoreInfo {
    fn default() -> Self {
        Self::new(0, "", 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scorer_type_from_id() {
        assert_eq!(ScorerType::from_id(0), Some(ScorerType::Invalid));
        assert_eq!(ScorerType::from_id(1), Some(ScorerType::Player));
        assert_eq!(ScorerType::from_id(2), Some(ScorerType::Entity));
        assert_eq!(ScorerType::from_id(3), Some(ScorerType::Fake));
        assert_eq!(ScorerType::from_id(4), None);
    }

    #[test]
    fn test_score_info_new() {
        let score = ScoreInfo::new(1, "kills", 10);
        assert_eq!(score.scoreboard_id, 1);
        assert_eq!(score.objective_id, "kills");
        assert_eq!(score.score, 10);
        assert_eq!(score.scorer_type, ScorerType::Invalid);
    }

    #[test]
    fn test_score_info_fake() {
        let score = ScoreInfo::fake(1, "kills", 10, "Steve");
        assert!(score.is_fake());
        assert_eq!(score.name, Some("Steve".to_string()));
    }

    #[test]
    fn test_score_info_entity() {
        let score = ScoreInfo::entity(1, "kills", 10, ScorerType::Player, 123);
        assert!(score.is_player());
        assert_eq!(score.entity_id, 123);
    }
}
