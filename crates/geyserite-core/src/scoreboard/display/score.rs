//! Scoreboard display score types
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score

use std::sync::atomic::{AtomicBool, Ordering};

/// Update type for scoreboard entries
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateType {
    /// No update needed
    #[default]
    Nothing,
    /// Entry was added
    Add,
    /// Entry was updated
    Update,
    /// Entry was removed
    Remove,
}

/// Score reference holding score data
#[derive(Debug, Clone)]
pub struct ScoreReference {
    /// Player/entry name
    pub name: String,
    /// Score value
    pub score: i32,
    /// Number format (if any)
    pub number_format: Option<NumberFormat>,
    /// Whether this reference was removed
    removed: bool,
}

impl ScoreReference {
    /// Create a new score reference
    pub fn new(name: impl Into<String>, score: i32) -> Self {
        Self {
            name: name.into(),
            score,
            number_format: None,
            removed: false,
        }
    }

    /// Set number format
    pub fn with_number_format(mut self, format: NumberFormat) -> Self {
        self.number_format = Some(format);
        self
    }

    /// Mark as removed
    pub fn mark_removed(&mut self) {
        self.removed = true;
    }

    /// Check if removed
    pub fn is_removed(&self) -> bool {
        self.removed
    }
}

/// Number format for scores
#[derive(Debug, Clone)]
pub enum NumberFormat {
    /// Blank format (hide number)
    Blank,
    /// Fixed text format
    Fixed(String),
    /// Styled format with styling
    Styled(String),
}

/// Base display score
///
/// Ported from: org/geysermc/geyser/scoreboard/display/score/DisplayScore.java
#[derive(Debug)]
pub struct DisplayScore {
    /// Unique score ID
    pub score_id: i64,
    /// Reference to score data
    pub reference: ScoreReference,
    /// Whether this score needs update
    needs_update: AtomicBool,
}

impl DisplayScore {
    /// Create a new display score
    pub fn new(score_id: i64, reference: ScoreReference) -> Self {
        Self {
            score_id,
            reference,
            needs_update: AtomicBool::new(true),
        }
    }

    /// Check if score should be updated
    pub fn should_update(&self) -> bool {
        self.needs_update.load(Ordering::Relaxed)
    }

    /// Mark as updated
    pub fn mark_updated(&self) {
        self.needs_update.store(false, Ordering::Relaxed);
    }

    /// Mark as needing update
    pub fn mark_needs_update(&self) {
        self.needs_update.store(true, Ordering::Relaxed);
    }

    /// Check if reference was removed
    pub fn reference_removed(&self) -> bool {
        self.reference.is_removed()
    }
}

/// Belowname display score (score shown below player name)
///
/// Ported from: org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
#[derive(Debug)]
pub struct BelownameDisplayScore {
    /// Base display score data
    pub base: DisplayScore,
    /// Associated player entity ID
    pub player_entity_id: i64,
}

impl BelownameDisplayScore {
    /// Create a new belowname display score
    pub fn new(score_id: i64, reference: ScoreReference, player_entity_id: i64) -> Self {
        Self {
            base: DisplayScore::new(score_id, reference),
            player_entity_id,
        }
    }

    /// Get the score reference
    pub fn reference(&self) -> &ScoreReference {
        &self.base.reference
    }

    /// Mark as updated
    pub fn mark_updated(&self) {
        self.base.mark_updated();
    }

    /// Check if should update
    pub fn should_update(&self) -> bool {
        self.base.should_update()
    }

    /// Check if reference removed
    pub fn reference_removed(&self) -> bool {
        self.base.reference_removed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_score_reference() {
        let mut reference = ScoreReference::new("player1", 100);
        assert_eq!(reference.name, "player1");
        assert_eq!(reference.score, 100);
        assert!(!reference.is_removed());

        reference.mark_removed();
        assert!(reference.is_removed());
    }

    #[test]
    fn test_display_score() {
        let reference = ScoreReference::new("test", 50);
        let score = DisplayScore::new(1, reference);

        assert!(score.should_update());
        score.mark_updated();
        assert!(!score.should_update());
    }

    #[test]
    fn test_belowname_score() {
        let reference = ScoreReference::new("player", 10);
        let score = BelownameDisplayScore::new(1, reference, 12345);

        assert_eq!(score.player_entity_id, 12345);
        assert_eq!(score.reference().score, 10);
    }

    #[test]
    fn test_number_format() {
        let reference = ScoreReference::new("test", 0)
            .with_number_format(NumberFormat::Fixed("hearts".to_string()));

        match reference.number_format {
            Some(NumberFormat::Fixed(s)) => assert_eq!(s, "hearts"),
            _ => panic!("Expected Fixed format"),
        }
    }
}
