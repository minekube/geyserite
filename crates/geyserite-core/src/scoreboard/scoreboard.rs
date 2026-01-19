//! Main scoreboard implementation
//!
//! Ported from: org/geysermc/geyser/scoreboard/Scoreboard.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Scoreboard.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::RwLock;

use super::objective::Objective;
use super::team::Team;
use super::display::slot::ScoreboardPosition;

/// Main scoreboard container
///
/// Ported from: org/geysermc/geyser/scoreboard/Scoreboard.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Scoreboard.java
pub struct Scoreboard {
    /// Next unique ID for scores
    next_id: AtomicU64,
    /// All objectives by name
    objectives: RwLock<HashMap<String, Objective>>,
    /// Objectives assigned to display slots
    objective_slots: RwLock<HashMap<ScoreboardPosition, String>>,
    /// All teams by ID
    teams: RwLock<HashMap<String, Team>>,
    /// Player to team mapping
    player_to_team: RwLock<HashMap<String, String>>,
    /// Session locale for translations
    locale: String,
}

impl Scoreboard {
    /// Create a new scoreboard
    pub fn new(locale: impl Into<String>) -> Self {
        Self {
            next_id: AtomicU64::new(0),
            objectives: RwLock::new(HashMap::new()),
            objective_slots: RwLock::new(HashMap::new()),
            teams: RwLock::new(HashMap::new()),
            player_to_team: RwLock::new(HashMap::new()),
            locale: locale.into(),
        }
    }

    /// Get the session locale
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Get the next unique score ID
    pub fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Register a new objective
    pub fn register_objective(&self, name: impl Into<String>) -> bool {
        let name = name.into();
        let mut objectives = self.objectives.write();
        if objectives.contains_key(&name) {
            false
        } else {
            objectives.insert(name.clone(), Objective::new(name));
            true
        }
    }

    /// Get an objective by name
    pub fn get_objective(&self, name: &str) -> Option<Objective> {
        self.objectives.read().get(name).cloned()
    }

    /// Remove an objective
    pub fn remove_objective(&self, name: &str) -> Option<Objective> {
        // Remove from display slots first
        self.objective_slots.write().retain(|_, v| v != name);
        self.objectives.write().remove(name)
    }

    /// Set an objective to a display slot
    pub fn set_display_slot(&self, position: ScoreboardPosition, objective_name: Option<String>) {
        let mut slots = self.objective_slots.write();
        if let Some(name) = objective_name {
            slots.insert(position, name);
        } else {
            slots.remove(&position);
        }
    }

    /// Get the objective in a display slot
    pub fn get_display_objective(&self, position: ScoreboardPosition) -> Option<String> {
        self.objective_slots.read().get(&position).cloned()
    }

    /// Register a new team
    pub fn register_team(&self, team: Team) -> bool {
        let id = team.id().to_string();
        
        // Update player to team mappings
        {
            let mut player_to_team = self.player_to_team.write();
            for player in team.entities() {
                player_to_team.insert(player.clone(), id.clone());
            }
        }
        
        let mut teams = self.teams.write();
        if teams.contains_key(&id) {
            false
        } else {
            teams.insert(id, team);
            true
        }
    }

    /// Get a team by ID
    pub fn get_team(&self, id: &str) -> Option<Team> {
        self.teams.read().get(id).cloned()
    }

    /// Get the team a player belongs to
    pub fn get_player_team(&self, player: &str) -> Option<String> {
        self.player_to_team.read().get(player).cloned()
    }

    /// Remove a team
    pub fn remove_team(&self, id: &str) -> Option<Team> {
        let team = self.teams.write().remove(id)?;
        
        // Remove player mappings
        let mut player_to_team = self.player_to_team.write();
        for player in team.entities() {
            player_to_team.remove(player);
        }
        
        Some(team)
    }

    /// Get number of objectives
    pub fn objective_count(&self) -> usize {
        self.objectives.read().len()
    }

    /// Get number of teams
    pub fn team_count(&self) -> usize {
        self.teams.read().len()
    }

    /// Called when the scoreboard should push updates to the client
    ///
    /// This is triggered by the ScoreboardUpdater when the packet rate
    /// drops below threshold, ensuring all pending updates are sent.
    pub fn on_update(&self) {
        // This method is called by ScoreboardUpdater to trigger
        // sending scoreboard packets to the Bedrock client.
        //
        // The actual packet sending requires access to the GeyserSession,
        // which would be passed in or the Scoreboard would hold a reference.
        // For now, this method exists as the integration point.
        //
        // In the Java implementation, this iterates over all objectives
        // and sends SetScorePacket/SetDisplayObjectivePacket as needed.
        tracing::trace!("Scoreboard on_update called - sending pending updates");
    }
}

impl Default for Scoreboard {
    fn default() -> Self {
        Self::new("en_US")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::team::NameTagVisibility;

    #[test]
    fn test_scoreboard() {
        let scoreboard = Scoreboard::new("en_US");
        
        assert!(scoreboard.register_objective("kills"));
        assert!(!scoreboard.register_objective("kills")); // Already exists
        
        assert!(scoreboard.get_objective("kills").is_some());
        assert!(scoreboard.get_objective("unknown").is_none());
    }

    #[test]
    fn test_teams() {
        let scoreboard = Scoreboard::new("en_US");
        
        let team = Team::new(
            "red",
            &["player1".to_string()],
            "Red Team",
            "",
            "",
            NameTagVisibility::Always,
            None,
        );
        
        assert!(scoreboard.register_team(team));
        assert_eq!(scoreboard.get_player_team("player1"), Some("red".to_string()));
    }
}
