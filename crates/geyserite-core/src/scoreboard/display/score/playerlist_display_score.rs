//! Player list display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/PlayerlistDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/PlayerlistDisplayScore.java

use bedrock_protocol_rs::types::ScoreInfo;
use bedrock_protocol_rs::types::ScorerType;

use super::display_score::DisplayScoreBase;

/// Display score for player list slot
///
/// For player references, the player's name is shown, so we only have to update
/// when the score value has changed.
pub struct PlayerlistDisplayScore {
    /// Base display score fields
    base: DisplayScoreBase,
    /// The Bedrock player ID (runtime entity ID)
    player_id: i64,
    /// Cached ScoreInfo for sending to the client
    cached_info: Option<ScoreInfo>,
}

impl PlayerlistDisplayScore {
    /// Create a new playerlist display score
    pub fn new(base: DisplayScoreBase, player_id: i64) -> Self {
        Self {
            base,
            player_id,
            cached_info: None,
        }
    }

    /// Check if this score needs to be updated
    ///
    /// For player references the player's name is shown,
    /// so we only have to update when the score has changed.
    pub fn should_update(&self) -> bool {
        if self.cached_info.is_none() {
            return true;
        }
        if let Some(ref info) = self.cached_info {
            return info.score != self.base.reference.score();
        }
        false
    }

    /// Update the cached score info
    ///
    /// # Arguments
    /// * `objective_id` - The unique objective ID from the display slot
    pub fn update(&mut self, objective_id: &str) {
        self.cached_info = Some(ScoreInfo::entity(
            self.base.id,
            objective_id,
            self.base.reference.score(),
            ScorerType::Player,
            self.player_id,
        ));
    }

    /// Get the cached ScoreInfo
    pub fn cached_info(&self) -> Option<&ScoreInfo> {
        self.cached_info.as_ref()
    }

    /// Check if this score exists (has been updated at least once)
    pub fn exists(&self) -> bool {
        self.cached_info.is_some()
    }

    /// Get the base display score fields
    pub fn base(&self) -> &DisplayScoreBase {
        &self.base
    }

    /// Get mutable access to the base display score fields
    pub fn base_mut(&mut self) -> &mut DisplayScoreBase {
        &mut self.base
    }
}
