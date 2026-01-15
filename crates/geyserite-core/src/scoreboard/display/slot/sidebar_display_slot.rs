//! Sidebar display slot
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/SidebarDisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/SidebarDisplaySlot.java

use crate::scoreboard::Objective;
use crate::session::GeyserSession;
use std::collections::HashMap;

/// Display slot for sidebar scoreboard
pub struct SidebarDisplaySlot {
    objective: Option<Objective>,
    scores: HashMap<String, i32>,
}

impl SidebarDisplaySlot {
    pub fn new() -> Self {
        Self {
            objective: None,
            scores: HashMap::new(),
        }
    }

    pub fn set_objective(&mut self, _session: &mut GeyserSession, objective: Option<Objective>) {
        self.objective = objective;
        // TODO: Update sidebar display
        // - Send SetDisplayObjectivePacket
        // - Clear existing scores
        // - Render new scores
    }

    pub fn add_score(&mut self, _session: &mut GeyserSession, display_name: String, score: i32) {
        self.scores.insert(display_name, score);
        // TODO: Add score to sidebar
        // - Create fake entity if needed
        // - Send SetScorePacket
    }

    pub fn remove_score(&mut self, _session: &mut GeyserSession, display_name: &str) {
        self.scores.remove(display_name);
        // TODO: Remove score from sidebar
        // - Send RemoveScoreInfoPacket
    }

    pub fn update_score(&mut self, _session: &mut GeyserSession, display_name: String, score: i32) {
        self.scores.insert(display_name, score);
        // TODO: Update existing score
    }
}

impl Default for SidebarDisplaySlot {
    fn default() -> Self {
        Self::new()
    }
}
