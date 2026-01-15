//! Base display score type
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/DisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/DisplayScore.java
//!
//! Uses composition pattern - DisplayScoreBase contains common fields,
//! DisplayScore trait defines behavior, and concrete types like BelownameDisplayScore
//! contain a DisplayScoreBase and implement DisplayScore.

use crate::scoreboard::{Objective, ScoreReference};
use crate::scoreboard::display::slot::DisplaySlot;

/// Base fields for all display scores
pub struct DisplayScoreBase {
    /// The slot this score is displayed in
    pub slot: Box<dyn DisplaySlot>,
    /// Unique ID for this display score
    pub id: i64,
    /// Reference to the actual score data
    pub reference: ScoreReference,
    /// Timestamp of last team update
    pub last_team_update: i64,
    /// Timestamp of last update
    pub last_update: i64,
}

impl DisplayScoreBase {
    pub fn new(slot: Box<dyn DisplaySlot>, id: i64, reference: ScoreReference) -> Self {
        Self {
            slot,
            id,
            reference,
            last_team_update: 0,
            last_update: 0,
        }
    }

    /// Check if this score should be updated
    pub fn should_update(&self) -> bool {
        self.reference.last_update() != self.last_update
    }

    /// Get the name of the score owner
    pub fn name(&self) -> &str {
        self.reference.name()
    }

    /// Get the score value
    pub fn score(&self) -> i32 {
        self.reference.score()
    }

    /// Check if the reference has been removed
    pub fn reference_removed(&self) -> bool {
        self.reference.is_removed()
    }

    /// Mark this score as updated
    pub fn mark_updated(&mut self) {
        // With the last update (also for team) we rather have an old lastUpdate
        // (and have to update again the next cycle) than potentially losing information
        // by fetching the lastUpdate after update was performed
        self.last_update = self.reference.last_update();
    }
}

/// Trait for display score types
pub trait DisplayScore {
    /// Update the display score
    fn update(&mut self, objective: &Objective);

    /// Get access to the base
    fn base(&self) -> &DisplayScoreBase;

    /// Get mutable access to the base
    fn base_mut(&mut self) -> &mut DisplayScoreBase;
}
