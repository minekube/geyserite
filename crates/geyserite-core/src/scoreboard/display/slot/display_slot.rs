//! Abstract base for display slots
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/DisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/DisplaySlot.java

use crate::scoreboard::Objective;
use crate::session::GeyserSession;

/// Abstract base class for all scoreboard display slots
pub struct DisplaySlot {
    objective_id: String,
    position_name: String,
}

impl DisplaySlot {
    pub fn new(objective: &Objective, slot_position: ScoreboardPosition) -> Self {
        Self {
            objective_id: format!("obj_{}", objective.objective_name()),
            position_name: Self::position_name_from_slot(slot_position),
        }
    }

    pub fn render(&self, _session: &mut GeyserSession) {
        // TODO: Render scoreboard display
        // - Call render0 with scores to add/remove
        // - Send packets to client
    }

    pub fn remove(&self, _session: &mut GeyserSession) {
        // TODO: Remove scoreboard display
        // - Send RemoveObjectivePacket
    }

    pub fn send_display_objective(&self, _session: &mut GeyserSession) {
        // TODO: Send SetDisplayObjectivePacket
    }

    pub fn send_remove_objective(&self, _session: &mut GeyserSession) {
        // TODO: Send RemoveObjectivePacket
    }

    pub fn objective_id(&self) -> &str {
        &self.objective_id
    }

    pub fn position_name(&self) -> &str {
        &self.position_name
    }

    fn position_name_from_slot(slot: ScoreboardPosition) -> String {
        match slot {
            ScoreboardPosition::BelowName => "belowname".to_string(),
            ScoreboardPosition::PlayerList => "list".to_string(),
            _ => "sidebar".to_string(),
        }
    }
}

/// Scoreboard slot positions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreboardPosition {
    BelowName,
    PlayerList,
    Sidebar,
    SidebarTeamRed,
    SidebarTeamAqua,
    SidebarTeamBlue,
    // ... other team colors
}
