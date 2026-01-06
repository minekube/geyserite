//! Scoreboard cache
//!
//! Ported from: org/geysermc/geyser/scoreboard/Scoreboard.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Scoreboard.java
//!
//! Manages scoreboard objectives, scores, and teams for a session.

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::session::GeyserSession;

/// Scoreboard position/display slot
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreboardPosition {
    /// Player list (tab menu)
    PlayerList,
    /// Sidebar (right side of screen)
    Sidebar,
    /// Below player name
    BelowName,
    /// Team-specific sidebars (one per team color)
    TeamSidebar(i32),
}

impl ScoreboardPosition {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => ScoreboardPosition::PlayerList,
            1 => ScoreboardPosition::Sidebar,
            2 => ScoreboardPosition::BelowName,
            3..=18 => ScoreboardPosition::TeamSidebar(id - 3),
            _ => ScoreboardPosition::Sidebar,
        }
    }
}

/// Objective render type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveRenderType {
    Integer,
    Hearts,
}

/// A scoreboard objective
#[derive(Debug, Clone)]
pub struct Objective {
    /// Objective name (identifier)
    pub name: String,
    /// Display name (shown to players)
    pub display_name: String,
    /// Render type
    pub render_type: ObjectiveRenderType,
    /// Display slot (if any)
    pub display_slot: Option<ScoreboardPosition>,
    /// Scores for this objective: owner -> score
    pub scores: HashMap<String, Score>,
}

impl Objective {
    pub fn new(name: String) -> Self {
        Self {
            name,
            display_name: String::new(),
            render_type: ObjectiveRenderType::Integer,
            display_slot: None,
            scores: HashMap::new(),
        }
    }

    pub fn update_properties(&mut self, display_name: String, render_type: ObjectiveRenderType) {
        self.display_name = display_name;
        self.render_type = render_type;
    }

    pub fn set_score(&mut self, owner: String, value: i32, display: Option<String>) {
        self.scores.insert(
            owner.clone(),
            Score {
                owner,
                value,
                display,
            },
        );
    }

    pub fn remove_score(&mut self, owner: &str) {
        self.scores.remove(owner);
    }

    pub fn has_display_slot(&self) -> bool {
        self.display_slot.is_some()
    }
}

/// A score entry
#[derive(Debug, Clone)]
pub struct Score {
    /// Score owner (player name or entity name)
    pub owner: String,
    /// Score value
    pub value: i32,
    /// Custom display text
    pub display: Option<String>,
}

/// A team
#[derive(Debug, Clone)]
pub struct Team {
    /// Team name (identifier)
    pub name: String,
    /// Display name
    pub display_name: String,
    /// Prefix for player names
    pub prefix: String,
    /// Suffix for player names
    pub suffix: String,
    /// Team color
    pub color: i32,
    /// Team members
    pub members: Vec<String>,
    /// Name tag visibility
    pub name_tag_visibility: NameTagVisibility,
    /// Collision rule
    pub collision_rule: CollisionRule,
}

impl Team {
    pub fn new(name: String) -> Self {
        Self {
            name,
            display_name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            color: 15, // White
            members: Vec::new(),
            name_tag_visibility: NameTagVisibility::Always,
            collision_rule: CollisionRule::Always,
        }
    }
}

/// Name tag visibility rule
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameTagVisibility {
    Always,
    Never,
    HideForOtherTeams,
    HideForOwnTeam,
}

impl NameTagVisibility {
    pub fn from_str(s: &str) -> Self {
        match s {
            "never" => NameTagVisibility::Never,
            "hideForOtherTeams" => NameTagVisibility::HideForOtherTeams,
            "hideForOwnTeam" => NameTagVisibility::HideForOwnTeam,
            _ => NameTagVisibility::Always,
        }
    }
}

/// Collision rule
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionRule {
    Always,
    Never,
    PushOtherTeams,
    PushOwnTeam,
}

impl CollisionRule {
    pub fn from_str(s: &str) -> Self {
        match s {
            "never" => CollisionRule::Never,
            "pushOtherTeams" => CollisionRule::PushOtherTeams,
            "pushOwnTeam" => CollisionRule::PushOwnTeam,
            _ => CollisionRule::Always,
        }
    }
}

/// Scoreboard cache for a session
pub struct Scoreboard {
    /// Next unique ID for scores
    next_id: AtomicI64,
    /// Objectives by name
    objectives: RwLock<HashMap<String, Objective>>,
    /// Display slots: position -> objective name
    display_slots: RwLock<HashMap<ScoreboardPosition, String>>,
    /// Teams by name
    teams: RwLock<HashMap<String, Team>>,
    /// Player to team mapping
    player_to_team: RwLock<HashMap<String, String>>,
}

impl Scoreboard {
    pub fn new() -> Self {
        Self {
            next_id: AtomicI64::new(0),
            objectives: RwLock::new(HashMap::new()),
            display_slots: RwLock::new(HashMap::new()),
            teams: RwLock::new(HashMap::new()),
            player_to_team: RwLock::new(HashMap::new()),
        }
    }

    /// Get the next unique ID
    pub fn next_id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Register a new objective
    pub fn register_objective(&self, name: &str) -> bool {
        let mut objectives = self.objectives.write();
        if objectives.contains_key(name) {
            return false;
        }
        objectives.insert(name.to_string(), Objective::new(name.to_string()));
        true
    }

    /// Get an objective by name
    pub fn get_objective(&self, name: &str) -> Option<Objective> {
        self.objectives.read().get(name).cloned()
    }

    /// Update an objective
    pub fn update_objective<F>(&self, name: &str, f: F)
    where
        F: FnOnce(&mut Objective),
    {
        if let Some(obj) = self.objectives.write().get_mut(name) {
            f(obj);
        }
    }

    /// Remove an objective
    pub fn remove_objective(&self, name: &str) {
        self.objectives.write().remove(name);
        // Also remove from display slots
        self.display_slots.write().retain(|_, v| v != name);
    }

    /// Set the display slot for an objective
    pub fn display_objective(&self, name: &str, position: ScoreboardPosition) {
        if name.is_empty() {
            // Clear the display slot
            self.display_slots.write().remove(&position);
        } else {
            self.display_slots
                .write()
                .insert(position, name.to_string());
            // Update the objective's display slot
            if let Some(obj) = self.objectives.write().get_mut(name) {
                obj.display_slot = Some(position);
            }
        }
    }

    /// Get the objective for a display slot
    pub fn get_display_objective(&self, position: ScoreboardPosition) -> Option<String> {
        self.display_slots.read().get(&position).cloned()
    }

    /// Set a score
    pub fn set_score(&self, objective: &str, owner: &str, value: i32, display: Option<String>) {
        if let Some(obj) = self.objectives.write().get_mut(objective) {
            obj.set_score(owner.to_string(), value, display);
        }
    }

    /// Remove a score
    pub fn reset_score(&self, owner: &str, objective: Option<&str>) {
        let mut objectives = self.objectives.write();
        if let Some(obj_name) = objective {
            if let Some(obj) = objectives.get_mut(obj_name) {
                obj.remove_score(owner);
            }
        } else {
            // Remove from all objectives
            for obj in objectives.values_mut() {
                obj.remove_score(owner);
            }
        }
    }

    /// Register a team
    pub fn register_team(&self, name: &str) -> bool {
        let mut teams = self.teams.write();
        if teams.contains_key(name) {
            return false;
        }
        teams.insert(name.to_string(), Team::new(name.to_string()));
        true
    }

    /// Get a team by name
    pub fn get_team(&self, name: &str) -> Option<Team> {
        self.teams.read().get(name).cloned()
    }

    /// Update a team
    pub fn update_team<F>(&self, name: &str, f: F)
    where
        F: FnOnce(&mut Team),
    {
        if let Some(team) = self.teams.write().get_mut(name) {
            f(team);
        }
    }

    /// Remove a team
    pub fn remove_team(&self, name: &str) {
        if let Some(team) = self.teams.write().remove(name) {
            // Remove player mappings
            let mut player_to_team = self.player_to_team.write();
            for member in &team.members {
                player_to_team.remove(member);
            }
        }
    }

    /// Add players to a team
    pub fn add_players_to_team(&self, team_name: &str, players: &[String]) {
        let mut teams = self.teams.write();
        let mut player_to_team = self.player_to_team.write();

        // First pass: collect players to remove from old teams
        let mut removals: Vec<(String, String)> = Vec::new();
        for player in players {
            if let Some(old_team_name) = player_to_team.get(player) {
                if old_team_name != team_name {
                    removals.push((player.clone(), old_team_name.clone()));
                }
            }
        }

        // Second pass: remove from old teams
        for (player, old_team_name) in &removals {
            if let Some(old_team) = teams.get_mut(old_team_name) {
                old_team.members.retain(|m| m != player);
            }
        }

        // Third pass: add to new team
        if let Some(team) = teams.get_mut(team_name) {
            for player in players {
                if !team.members.contains(player) {
                    team.members.push(player.clone());
                }
                player_to_team.insert(player.clone(), team_name.to_string());
            }
        }
    }

    /// Remove players from a team
    pub fn remove_players_from_team(&self, team_name: &str, players: &[String]) {
        let mut teams = self.teams.write();
        let mut player_to_team = self.player_to_team.write();

        if let Some(team) = teams.get_mut(team_name) {
            for player in players {
                team.members.retain(|m| m != player);
                if player_to_team.get(player) == Some(&team_name.to_string()) {
                    player_to_team.remove(player);
                }
            }
        }
    }

    /// Get a player's team
    pub fn get_player_team(&self, player: &str) -> Option<String> {
        self.player_to_team.read().get(player).cloned()
    }

    /// Called when the scoreboard is updated - sends packets to Bedrock
    pub fn on_update(&self, session: &GeyserSession) {
        // TODO: Send SetScorePacket and SetDisplayObjectivePacket to Bedrock
        // This is called after scoreboard changes to batch updates
        self.send_scoreboard_packets(session);
    }

    /// Send scoreboard packets to Bedrock client
    fn send_scoreboard_packets(&self, session: &GeyserSession) {
        use bedrockrs_proto::v786::enums::{ObjectiveSortOrder, ScorePacketType, ScorePacketInfoChangeEntry};
        use bedrockrs_proto::v786::packets::{SetDisplayObjectivePacket, SetScorePacket};
        use bedrockrs_proto::v786::types::ScoreboardId;
        use bedrockrs_proto::v786::GamePackets;

        let objectives = self.objectives.read();
        let display_slots = self.display_slots.read();

        // Send display objective packets for sidebar (main scoreboard display)
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::Sidebar) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket {
                    display_slot_name: "sidebar".to_string(),
                    objective_name: objective.name.clone(),
                    objective_display_name: objective.display_name.clone(),
                    criteria_name: "dummy".to_string(),
                    sort_order: ObjectiveSortOrder::Descending,
                };
                session.queue_upstream_packet(GamePackets::SetDisplayObjective(display_packet));

                // Send scores for this objective
                let score_entries: Vec<ScorePacketInfoChangeEntry> = objective.scores
                    .iter()
                    .enumerate()
                    .map(|(idx, (_owner, score))| {
                        ScorePacketInfoChangeEntry {
                            id: ScoreboardId {
                                id: (idx as i64 + 1),
                            },
                            objective_name: objective.name.clone(),
                            score_value: score.value,
                        }
                    })
                    .collect();

                if !score_entries.is_empty() {
                    let score_packet = SetScorePacket {
                        score_packet_type: ScorePacketType::Change {
                            score_packet_info: score_entries,
                        },
                    };
                    session.queue_upstream_packet(GamePackets::SetScore(score_packet));
                }

                tracing::trace!("Sent scoreboard update for sidebar: {}", obj_name);
            }
        }

        // Send display objective for player list (below names in tab list)
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::PlayerList) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket {
                    display_slot_name: "list".to_string(),
                    objective_name: objective.name.clone(),
                    objective_display_name: objective.display_name.clone(),
                    criteria_name: "dummy".to_string(),
                    sort_order: ObjectiveSortOrder::Ascending,
                };
                session.queue_upstream_packet(GamePackets::SetDisplayObjective(display_packet));
                tracing::trace!("Sent scoreboard update for list: {}", obj_name);
            }
        }

        // Send display objective for below name
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::BelowName) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket {
                    display_slot_name: "belowname".to_string(),
                    objective_name: objective.name.clone(),
                    objective_display_name: objective.display_name.clone(),
                    criteria_name: "dummy".to_string(),
                    sort_order: ObjectiveSortOrder::Ascending,
                };
                session.queue_upstream_packet(GamePackets::SetDisplayObjective(display_packet));
                tracing::trace!("Sent scoreboard update for belowname: {}", obj_name);
            }
        }
    }

    /// Clear all scoreboard data
    pub fn clear(&self) {
        self.objectives.write().clear();
        self.display_slots.write().clear();
        self.teams.write().clear();
        self.player_to_team.write().clear();
    }

    /// Reset the scoreboard (same as clear)
    ///
    /// Used during configuration phase transition to prepare for new scoreboard data.
    pub fn reset(&self) {
        self.clear();
    }
}

impl Default for Scoreboard {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_objective_registration() {
        let scoreboard = Scoreboard::new();
        assert!(scoreboard.register_objective("test"));
        assert!(!scoreboard.register_objective("test")); // Already exists
        assert!(scoreboard.get_objective("test").is_some());
    }

    #[test]
    fn test_scores() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 10, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
    }

    #[test]
    fn test_teams() {
        let scoreboard = Scoreboard::new();
        assert!(scoreboard.register_team("red"));
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        let team = scoreboard.get_team("red").unwrap();
        assert!(team.members.contains(&"Player1".to_string()));
        assert_eq!(
            scoreboard.get_player_team("Player1"),
            Some("red".to_string())
        );
    }
}
