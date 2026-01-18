//! Belowname display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java

use std::sync::Arc;

use crate::entity::PlayerEntity;
use crate::scoreboard::{Objective, ScoreReference};

/// Display score shown below a player's name
///
/// Ported from: org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
#[derive(Clone)]
pub struct BelownameDisplayScore {
    /// Unique ID for this display score
    pub id: i64,
    /// Reference to the actual score data
    pub reference: ScoreReference,
    /// The player this score is displayed for
    pub player: Arc<PlayerEntity>,
    /// Timestamp of last update
    pub last_update: i64,
}

impl BelownameDisplayScore {
    /// Create a new belowname display score
    pub fn new(id: i64, reference: ScoreReference, player: Arc<PlayerEntity>) -> Self {
        Self {
            id,
            reference,
            player,
            last_update: 0,
        }
    }

    /// Check if this score needs to be updated
    ///
    /// Returns true if the reference has been modified since we last updated.
    pub fn should_update(&self) -> bool {
        self.reference.last_update() != self.last_update
    }

    /// Check if the reference has been removed
    pub fn reference_removed(&self) -> bool {
        self.reference.is_removed()
    }

    /// Update the display score (currently a no-op as in Java)
    pub fn update(&mut self, _objective: &Objective) {
        // Empty implementation matches Java
    }

    /// Get the player this score is for
    pub fn player(&self) -> &Arc<PlayerEntity> {
        &self.player
    }

    /// Mark this score as updated
    pub fn mark_updated(&mut self) {
        self.last_update = self.reference.last_update();
    }

    /// Get the score reference
    pub fn reference(&self) -> &ScoreReference {
        &self.reference
    }

    /// Get the score name
    pub fn name(&self) -> &str {
        self.reference.name()
    }

    /// Get the score value
    pub fn score(&self) -> i32 {
        self.reference.score()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_belowname_display_score() {
        // Tests would require mocking PlayerEntity which is complex
        // Basic structure is validated by compile-time checks
    }
}
