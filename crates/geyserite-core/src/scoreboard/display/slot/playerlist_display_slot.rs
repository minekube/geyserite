//! Player list display slot
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/PlayerlistDisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/PlayerlistDisplaySlot.java

use crate::scoreboard::Objective;
use crate::session::GeyserSession;

/// Display slot for player list scoreboard
pub struct PlayerlistDisplaySlot {
    objective: Option<Objective>,
}

impl PlayerlistDisplaySlot {
    pub fn new() -> Self {
        Self { objective: None }
    }

    pub fn set_objective(&mut self, _session: &mut GeyserSession, objective: Option<Objective>) {
        self.objective = objective;
        // TODO: Update player list display
        // - Send SetDisplayObjectivePacket
        // - Render scores for all players
    }

    pub fn add_score(&mut self, _session: &mut GeyserSession, _player_name: &str, _score: i32) {
        // TODO: Add score to player list
    }

    pub fn remove_score(&mut self, _session: &mut GeyserSession, _player_name: &str) {
        // TODO: Remove score from player list
    }
}

impl Default for PlayerlistDisplaySlot {
    fn default() -> Self {
        Self::new()
    }
}
