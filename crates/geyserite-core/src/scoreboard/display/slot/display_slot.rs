//! Abstract base for display slots
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/DisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/DisplaySlot.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{RemoveObjectivePacket, SetDisplayObjectivePacket};
use parking_lot::RwLock;

use crate::scoreboard::{Objective, TeamColor, UpdateType};
use crate::session::GeyserSession;

/// Scoreboard slot positions from Java Edition protocol
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/scoreboard/ScoreboardPosition.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreboardPosition {
    PlayerList,
    Sidebar,
    BelowName,
    SidebarTeamBlack,
    SidebarTeamDarkBlue,
    SidebarTeamDarkGreen,
    SidebarTeamDarkAqua,
    SidebarTeamDarkRed,
    SidebarTeamDarkPurple,
    SidebarTeamGold,
    SidebarTeamGray,
    SidebarTeamDarkGray,
    SidebarTeamBlue,
    SidebarTeamGreen,
    SidebarTeamAqua,
    SidebarTeamRed,
    SidebarTeamLightPurple,
    SidebarTeamYellow,
    SidebarTeamWhite,
}

impl ScoreboardPosition {
    /// Get the category for this slot position.
    /// Team-colored sidebars map to Sidebar.
    pub fn slot_category(&self) -> ScoreboardPosition {
        match self {
            ScoreboardPosition::BelowName => ScoreboardPosition::BelowName,
            ScoreboardPosition::PlayerList => ScoreboardPosition::PlayerList,
            _ => ScoreboardPosition::Sidebar,
        }
    }

    /// Get the Bedrock position name for this slot
    pub fn position_name(&self) -> &'static str {
        match self {
            ScoreboardPosition::BelowName => "belowname",
            ScoreboardPosition::PlayerList => "list",
            _ => "sidebar",
        }
    }

    /// Get the team color associated with this slot, if any
    pub fn team_color(&self) -> Option<TeamColor> {
        match self {
            ScoreboardPosition::SidebarTeamBlack => Some(TeamColor::Black),
            ScoreboardPosition::SidebarTeamDarkBlue => Some(TeamColor::DarkBlue),
            ScoreboardPosition::SidebarTeamDarkGreen => Some(TeamColor::DarkGreen),
            ScoreboardPosition::SidebarTeamDarkAqua => Some(TeamColor::DarkAqua),
            ScoreboardPosition::SidebarTeamDarkRed => Some(TeamColor::DarkRed),
            ScoreboardPosition::SidebarTeamDarkPurple => Some(TeamColor::DarkPurple),
            ScoreboardPosition::SidebarTeamGold => Some(TeamColor::Gold),
            ScoreboardPosition::SidebarTeamGray => Some(TeamColor::Gray),
            ScoreboardPosition::SidebarTeamDarkGray => Some(TeamColor::DarkGray),
            ScoreboardPosition::SidebarTeamBlue => Some(TeamColor::Blue),
            ScoreboardPosition::SidebarTeamGreen => Some(TeamColor::Green),
            ScoreboardPosition::SidebarTeamAqua => Some(TeamColor::Aqua),
            ScoreboardPosition::SidebarTeamRed => Some(TeamColor::Red),
            ScoreboardPosition::SidebarTeamLightPurple => Some(TeamColor::LightPurple),
            ScoreboardPosition::SidebarTeamYellow => Some(TeamColor::Yellow),
            ScoreboardPosition::SidebarTeamWhite => Some(TeamColor::White),
            _ => None,
        }
    }
}

/// Base struct for scoreboard display slots.
///
/// Each display slot manages the display of an objective in a specific
/// position (sidebar, player list, or below name). One objective can be
/// shared across multiple slots, but each slot has its own ID and may
/// filter which scores to display.
pub struct DisplaySlot {
    /// The session this slot belongs to
    session: Arc<GeyserSession>,
    /// The objective being displayed
    objective: Arc<RwLock<Objective>>,
    /// Unique ID for this display slot (different from objective name since
    /// one objective can be in multiple slots)
    objective_id: String,
    /// The slot position
    slot: ScoreboardPosition,
    /// Team color for team-colored sidebars
    team_color: Option<TeamColor>,
    /// Bedrock position name ("sidebar", "list", "belowname")
    position_name: &'static str,
    /// Current update type
    update_type: UpdateType,
}

impl DisplaySlot {
    /// Create a new display slot.
    ///
    /// # Arguments
    /// * `session` - The session this slot belongs to
    /// * `objective` - The objective to display
    /// * `slot` - The slot position
    /// * `next_id` - A unique ID for this slot
    pub fn new(
        session: Arc<GeyserSession>,
        objective: Arc<RwLock<Objective>>,
        slot: ScoreboardPosition,
        next_id: u64,
    ) -> Self {
        Self {
            session,
            objective,
            objective_id: next_id.to_string(),
            team_color: slot.team_color(),
            position_name: slot.position_name(),
            slot,
            update_type: UpdateType::Add,
        }
    }

    /// Get the session
    pub fn session(&self) -> &Arc<GeyserSession> {
        &self.session
    }

    /// Get the objective
    pub fn objective(&self) -> &Arc<RwLock<Objective>> {
        &self.objective
    }

    /// Get the unique objective ID for this slot
    pub fn objective_id(&self) -> &str {
        &self.objective_id
    }

    /// Get the slot position
    pub fn position(&self) -> ScoreboardPosition {
        self.slot
    }

    /// Get the team color, if any
    pub fn team_color(&self) -> Option<TeamColor> {
        self.team_color
    }

    /// Get the Bedrock position name
    pub fn position_name(&self) -> &'static str {
        self.position_name
    }

    /// Get the current update type
    pub fn update_type(&self) -> UpdateType {
        self.update_type
    }

    /// Set the update type
    pub fn set_update_type(&mut self, update_type: UpdateType) {
        self.update_type = update_type;
    }

    /// Mark this slot as needing an update.
    /// Only changes if current state is Nothing.
    pub fn mark_needs_update(&mut self) {
        if self.update_type == UpdateType::Nothing {
            self.update_type = UpdateType::Update;
        }
    }

    /// Remove this display slot.
    /// Sets update type to Remove and sends RemoveObjectivePacket.
    pub fn remove(&mut self) {
        self.update_type = UpdateType::Remove;
        self.send_remove_objective();
    }

    /// Send SetDisplayObjectivePacket to the client.
    pub fn send_display_objective(&self) {
        let objective = self.objective.read();
        let packet = SetDisplayObjectivePacket::new(
            self.position_name,
            &self.objective_id,
            objective.display_name(),
            "dummy",
            1, // 0 = ascending, 1 = descending
        );
        self.session.send_packet(&packet);
    }

    /// Send RemoveObjectivePacket to the client.
    pub fn send_remove_objective(&self) {
        let packet = RemoveObjectivePacket::new(&self.objective_id);
        self.session.send_packet(&packet);
    }
}
