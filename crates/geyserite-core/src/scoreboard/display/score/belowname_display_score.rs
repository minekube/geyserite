//! Belowname display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java

use crate::entity::r#type::player::PlayerEntity;
use crate::scoreboard::{Objective, ScoreReference};

/// Display score shown below a player's name
pub struct BelownameDisplayScore {
    /// Unique ID for this display score
    pub id: i64,
    /// Reference to the actual score data
    pub reference: ScoreReference,
    /// The player this score is displayed for
    pub player: PlayerEntity,
    /// Timestamp of last update
    pub last_update: i64,
}

impl BelownameDisplayScore {
    pub fn new(id: i64, reference: ScoreReference, player: PlayerEntity) -> Self {
        Self {
            id,
            reference,
            player,
            last_update: 0,
        }
    }

    /// Update the display score (currently a no-op as in Java)
    pub fn update(&mut self, _objective: &Objective) {
        // Empty implementation matches Java
    }

    /// Get the player this score is for
    pub fn player(&self) -> &PlayerEntity {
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
}
