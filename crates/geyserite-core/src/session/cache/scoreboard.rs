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

/// Update type for scoreboard operations
///
/// Ported from: org/geysermc/geyser/scoreboard/UpdateType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/UpdateType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateType {
    /// Remove the element
    Remove,
    /// Nothing has changed
    Nothing,
    /// Add a new element
    Add,
    /// Update an existing element (only used in Objective)
    Update,
}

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
    /// Team members (player names or entity UUIDs)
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

    /// Check if a team identifier (player name or entity UUID) is a member of this team
    pub fn contains_member(&self, identifier: &str) -> bool {
        self.members.contains(&identifier.to_string())
    }

    /// Format a score/name with team prefix and suffix
    ///
    /// Ported from: Java's Team.displayName(String score).
    /// Applies team color and prefix/suffix to create the final display name.
    ///
    /// Format: `chatColor + prefix + reset + chatColor + score + reset + chatColor + suffix`
    pub fn format_display_name(&self, score: &str) -> String {
        let mut chat_color = chat_color_for(self.color);
        let reset = "§r";

        // Most sidebar plugins will use the reset color, because they don't want color.
        // Skip the unneeded double reset color in that case (matches Java's Team.displayName).
        if chat_color == reset {
            chat_color = "";
        }
        format!(
            "{chat_color}{}{reset}{chat_color}{score}{reset}{chat_color}{}",
            self.prefix, self.suffix
        )
    }
}

/// Get chat color code for a team color.
///
/// Ported from: Java's `ChatColor.chatColorFor(TeamColor)`. `color` is the Bedrock/Java
/// `TeamColor` ordinal (0-15 are the 16 standard colors, matching the trailing hex digit of
/// their `§` code exactly; 16-20 are the format-only colors; anything else - including
/// `TeamColor.RESET` (21) - falls back to reset).
fn chat_color_for(color: i32) -> &'static str {
    match color {
        0..=9 => match color {
            0 => "§0",
            1 => "§1",
            2 => "§2",
            3 => "§3",
            4 => "§4",
            5 => "§5",
            6 => "§6",
            7 => "§7",
            8 => "§8",
            _ => "§9",
        },
        10 => "§a", // Green
        11 => "§b", // Aqua
        12 => "§c", // Red
        13 => "§d", // Light purple
        14 => "§e", // Yellow
        15 => "§f", // White
        16 => "§k", // Obfuscated
        17 => "§l", // Bold
        // Strikethrough and underlined do not exist on Bedrock (see MCPE-41729)
        18 | 19 => "",
        20 => "§o", // Italic
        _ => "§r",  // Reset (21), and any unknown value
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

    /// Get the team a scoreboard identifier (player username, or entity UUID string) belongs to.
    ///
    /// Ported from: Java's `Scoreboard.getTeamFor(String)`. Used by `Entity.setNametag()` and
    /// `Entity.updateNametag()` to look up team styling for a given entity/player.
    pub fn get_team_for(&self, identifier: &str) -> Option<Team> {
        let team_name = self.player_to_team.read().get(identifier).cloned()?;
        self.teams.read().get(&team_name).cloned()
    }

    /// Whether `team`'s nametag styling should be visible to `viewer_identifier`.
    ///
    /// Ported from: Java's `Team.isVisibleFor(String)`. `viewer_identifier` is always the local
    /// session player's own team identifier (their username) - matching Java's
    /// `LivingEntity.updateNametag()`, which always checks visibility against
    /// `session.getPlayerEntity().getUsername()`, never the entity being displayed.
    pub fn is_team_visible_for(&self, team: &Team, viewer_identifier: &str) -> bool {
        match team.name_tag_visibility {
            NameTagVisibility::HideForOtherTeams => {
                // Player must be in a team in order for HIDE_FOR_OTHER_TEAMS to be triggered
                match self.get_player_team(viewer_identifier) {
                    None => true,
                    Some(viewer_team_name) => viewer_team_name == team.name,
                }
            }
            NameTagVisibility::HideForOwnTeam => !team.contains_member(viewer_identifier),
            NameTagVisibility::Always => true,
            NameTagVisibility::Never => false,
        }
    }

    /// Called when the scoreboard is updated - sends packets to Bedrock
    ///
    /// Sends SetScorePacket and SetDisplayObjectivePacket for all active display slots.
    pub fn on_update(&self, session: &GeyserSession) {
        self.send_scoreboard_packets(session);
    }

    /// Send scoreboard packets to Bedrock client
    fn send_scoreboard_packets(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{ScoreInfo, SetDisplayObjectivePacket, SetScorePacket};

        let objectives = self.objectives.read();
        let display_slots = self.display_slots.read();

        // Send display objective packets for sidebar (main scoreboard display)
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::Sidebar) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket::new(
                    "sidebar",
                    &objective.name,
                    &objective.display_name,
                    "dummy",
                    1, // Descending sort order
                );
                session.send_packet(&display_packet);

                // Send scores for this objective
                let score_entries: Vec<ScoreInfo> = objective.scores
                    .iter()
                    .enumerate()
                    .map(|(idx, (owner, score))| {
                        ScoreInfo::for_fake(
                            idx as i64 + 1,
                            objective.name.clone(),
                            score.value,
                            score.display.as_ref().unwrap_or(owner).clone(),
                        )
                    })
                    .collect();

                if !score_entries.is_empty() {
                    let score_packet = SetScorePacket::set(score_entries);
                    session.send_packet(&score_packet);
                }

                tracing::trace!("Sent scoreboard update for sidebar: {}", obj_name);
            }
        }

        // Send display objective for player list (below names in tab list)
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::PlayerList) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket::list(
                    &objective.name,
                    &objective.display_name,
                );
                session.send_packet(&display_packet);
                tracing::trace!("Sent scoreboard update for list: {}", obj_name);
            }
        }

        // Send display objective for below name
        if let Some(obj_name) = display_slots.get(&ScoreboardPosition::BelowName) {
            if let Some(objective) = objectives.get(obj_name) {
                let display_packet = SetDisplayObjectivePacket::below_name(
                    &objective.name,
                    &objective.display_name,
                );
                session.send_packet(&display_packet);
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

    // ==================== ScoreboardPosition Tests ====================

    #[test]
    fn test_scoreboard_position_from_id() {
        assert_eq!(ScoreboardPosition::from_id(0), ScoreboardPosition::PlayerList);
        assert_eq!(ScoreboardPosition::from_id(1), ScoreboardPosition::Sidebar);
        assert_eq!(ScoreboardPosition::from_id(2), ScoreboardPosition::BelowName);
        assert_eq!(
            ScoreboardPosition::from_id(3),
            ScoreboardPosition::TeamSidebar(0)
        );
        assert_eq!(
            ScoreboardPosition::from_id(18),
            ScoreboardPosition::TeamSidebar(15)
        );
        assert_eq!(ScoreboardPosition::from_id(999), ScoreboardPosition::Sidebar); // Default
    }

    // ==================== Name Tag Visibility Tests ====================

    #[test]
    fn test_name_tag_visibility_from_str() {
        assert_eq!(
            NameTagVisibility::from_str("always"),
            NameTagVisibility::Always
        );
        assert_eq!(
            NameTagVisibility::from_str("never"),
            NameTagVisibility::Never
        );
        assert_eq!(
            NameTagVisibility::from_str("hideForOtherTeams"),
            NameTagVisibility::HideForOtherTeams
        );
        assert_eq!(
            NameTagVisibility::from_str("hideForOwnTeam"),
            NameTagVisibility::HideForOwnTeam
        );
        assert_eq!(
            NameTagVisibility::from_str("invalid"),
            NameTagVisibility::Always
        ); // Default
    }

    #[test]
    fn test_name_tag_visibility_always_is_default() {
        let team = Team::new("test".to_string());
        assert_eq!(team.name_tag_visibility, NameTagVisibility::Always);
    }

    // ==================== Collision Rule Tests ====================

    #[test]
    fn test_collision_rule_from_str() {
        assert_eq!(CollisionRule::from_str("always"), CollisionRule::Always);
        assert_eq!(CollisionRule::from_str("never"), CollisionRule::Never);
        assert_eq!(
            CollisionRule::from_str("pushOtherTeams"),
            CollisionRule::PushOtherTeams
        );
        assert_eq!(CollisionRule::from_str("pushOwnTeam"), CollisionRule::PushOwnTeam);
        assert_eq!(CollisionRule::from_str("invalid"), CollisionRule::Always); // Default
    }

    #[test]
    fn test_collision_rule_always_is_default() {
        let team = Team::new("test".to_string());
        assert_eq!(team.collision_rule, CollisionRule::Always);
    }

    // ==================== Objective Tests ====================

    #[test]
    fn test_objective_registration() {
        let scoreboard = Scoreboard::new();
        assert!(scoreboard.register_objective("test"));
        assert!(!scoreboard.register_objective("test")); // Already exists
        assert!(scoreboard.get_objective("test").is_some());
    }

    #[test]
    fn test_objective_creation_defaults() {
        let objective = Objective::new("kills".to_string());
        assert_eq!(objective.name, "kills");
        assert_eq!(objective.display_name, "");
        assert_eq!(objective.render_type, ObjectiveRenderType::Integer);
        assert_eq!(objective.display_slot, None);
        assert!(objective.scores.is_empty());
    }

    #[test]
    fn test_objective_update_properties() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.update_objective("test", |obj| {
            obj.update_properties("Test Objective".to_string(), ObjectiveRenderType::Hearts);
        });

        let obj = scoreboard.get_objective("test").unwrap();
        assert_eq!(obj.display_name, "Test Objective");
        assert_eq!(obj.render_type, ObjectiveRenderType::Hearts);
    }

    #[test]
    fn test_objective_removal() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        assert!(scoreboard.get_objective("test").is_some());
        scoreboard.remove_objective("test");
        assert!(scoreboard.get_objective("test").is_none());
    }

    // ==================== Score Tests ====================

    #[test]
    fn test_set_score() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 10, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
    }

    #[test]
    fn test_set_score_with_display() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("money");
        scoreboard.set_score("money", "Player1", 100, Some("$100".to_string()));

        let obj = scoreboard.get_objective("money").unwrap();
        let score = obj.scores.get("Player1").unwrap();
        assert_eq!(score.value, 100);
        assert_eq!(score.display, Some("$100".to_string()));
    }

    #[test]
    fn test_score_update() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 5, None);
        scoreboard.set_score("kills", "Player1", 10, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
    }

    #[test]
    fn test_reset_score_specific_objective() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.register_objective("deaths");
        scoreboard.set_score("kills", "Player1", 10, None);
        scoreboard.set_score("deaths", "Player1", 5, None);

        scoreboard.reset_score("Player1", Some("kills"));

        let kills = scoreboard.get_objective("kills").unwrap();
        let deaths = scoreboard.get_objective("deaths").unwrap();
        assert!(kills.scores.get("Player1").is_none());
        assert!(deaths.scores.get("Player1").is_some());
    }

    #[test]
    fn test_reset_score_all_objectives() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.register_objective("deaths");
        scoreboard.set_score("kills", "Player1", 10, None);
        scoreboard.set_score("deaths", "Player1", 5, None);

        scoreboard.reset_score("Player1", None);

        let kills = scoreboard.get_objective("kills").unwrap();
        let deaths = scoreboard.get_objective("deaths").unwrap();
        assert!(kills.scores.get("Player1").is_none());
        assert!(deaths.scores.get("Player1").is_none());
    }

    #[test]
    fn test_multiple_scores_same_objective() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 10, None);
        scoreboard.set_score("kills", "Player2", 7, None);
        scoreboard.set_score("kills", "Player3", 15, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.len(), 3);
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
        assert_eq!(obj.scores.get("Player2").unwrap().value, 7);
        assert_eq!(obj.scores.get("Player3").unwrap().value, 15);
    }

    // ==================== Display Slot Tests ====================

    #[test]
    fn test_display_objective_sidebar() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.display_objective("test", ScoreboardPosition::Sidebar);

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::Sidebar),
            Some("test".to_string())
        );
    }

    #[test]
    fn test_display_objective_playerlist() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("money");
        scoreboard.display_objective("money", ScoreboardPosition::PlayerList);

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::PlayerList),
            Some("money".to_string())
        );
    }

    #[test]
    fn test_display_objective_belowname() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("health");
        scoreboard.display_objective("health", ScoreboardPosition::BelowName);

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::BelowName),
            Some("health".to_string())
        );
    }

    #[test]
    fn test_clear_display_slot() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.display_objective("test", ScoreboardPosition::Sidebar);
        scoreboard.display_objective("", ScoreboardPosition::Sidebar);

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::Sidebar),
            None
        );
    }

    #[test]
    fn test_multiple_display_slots() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.register_objective("money");
        scoreboard.register_objective("health");

        scoreboard.display_objective("kills", ScoreboardPosition::Sidebar);
        scoreboard.display_objective("money", ScoreboardPosition::PlayerList);
        scoreboard.display_objective("health", ScoreboardPosition::BelowName);

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::Sidebar),
            Some("kills".to_string())
        );
        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::PlayerList),
            Some("money".to_string())
        );
        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::BelowName),
            Some("health".to_string())
        );
    }

    #[test]
    fn test_objective_display_slot_updated() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.display_objective("test", ScoreboardPosition::Sidebar);

        let obj = scoreboard.get_objective("test").unwrap();
        assert_eq!(obj.display_slot, Some(ScoreboardPosition::Sidebar));
    }

    #[test]
    fn test_objective_removal_clears_display_slot() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.display_objective("test", ScoreboardPosition::Sidebar);
        scoreboard.remove_objective("test");

        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::Sidebar),
            None
        );
    }

    // ==================== Team Tests ====================

    #[test]
    fn test_team_registration() {
        let scoreboard = Scoreboard::new();
        assert!(scoreboard.register_team("red"));
        assert!(!scoreboard.register_team("red")); // Already exists
        assert!(scoreboard.get_team("red").is_some());
    }

    #[test]
    fn test_team_creation_defaults() {
        let team = Team::new("test".to_string());
        assert_eq!(team.name, "test");
        assert_eq!(team.display_name, "");
        assert_eq!(team.prefix, "");
        assert_eq!(team.suffix, "");
        assert_eq!(team.color, 15); // White
        assert!(team.members.is_empty());
        assert_eq!(team.name_tag_visibility, NameTagVisibility::Always);
        assert_eq!(team.collision_rule, CollisionRule::Always);
    }

    #[test]
    fn test_add_players_to_team() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string(), "Player2".to_string()]);

        let team = scoreboard.get_team("red").unwrap();
        assert_eq!(team.members.len(), 2);
        assert!(team.members.contains(&"Player1".to_string()));
        assert!(team.members.contains(&"Player2".to_string()));
    }

    #[test]
    fn test_player_to_team_mapping() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        assert_eq!(
            scoreboard.get_player_team("Player1"),
            Some("red".to_string())
        );
    }

    #[test]
    fn test_remove_players_from_team() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string(), "Player2".to_string()]);
        scoreboard.remove_players_from_team("red", &["Player1".to_string()]);

        let team = scoreboard.get_team("red").unwrap();
        assert_eq!(team.members.len(), 1);
        assert!(team.members.contains(&"Player2".to_string()));
        assert_eq!(scoreboard.get_player_team("Player1"), None);
    }

    #[test]
    fn test_team_removal() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);
        scoreboard.remove_team("red");

        assert!(scoreboard.get_team("red").is_none());
        assert_eq!(scoreboard.get_player_team("Player1"), None);
    }

    #[test]
    fn test_player_switch_teams() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.register_team("blue");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);
        scoreboard.add_players_to_team("blue", &["Player1".to_string()]);

        let red = scoreboard.get_team("red").unwrap();
        let blue = scoreboard.get_team("blue").unwrap();
        assert!(!red.members.contains(&"Player1".to_string()));
        assert!(blue.members.contains(&"Player1".to_string()));
        assert_eq!(
            scoreboard.get_player_team("Player1"),
            Some("blue".to_string())
        );
    }

    #[test]
    fn test_team_properties() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("test");
        scoreboard.update_team("test", |team| {
            team.display_name = "Test Team".to_string();
            team.prefix = "§6[T] §r".to_string();
            team.suffix = "".to_string();
            team.color = 6; // Gold
            team.name_tag_visibility = NameTagVisibility::HideForOtherTeams;
        });

        let team = scoreboard.get_team("test").unwrap();
        assert_eq!(team.display_name, "Test Team");
        assert_eq!(team.prefix, "§6[T] §r");
        assert_eq!(team.color, 6);
        assert_eq!(
            team.name_tag_visibility,
            NameTagVisibility::HideForOtherTeams
        );
    }

    // ==================== Scoreboard Clear/Reset Tests ====================

    #[test]
    fn test_clear_scoreboard() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        scoreboard.register_team("red");
        scoreboard.set_score("test", "Player1", 10, None);
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        scoreboard.clear();

        assert!(scoreboard.get_objective("test").is_none());
        assert!(scoreboard.get_team("red").is_none());
        assert_eq!(scoreboard.get_player_team("Player1"), None);
    }

    #[test]
    fn test_next_id_increments() {
        let scoreboard = Scoreboard::new();
        let id1 = scoreboard.next_id();
        let id2 = scoreboard.next_id();
        let id3 = scoreboard.next_id();

        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        assert_eq!(id3, 2);
    }

    #[test]
    fn test_has_display_slot() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("test");
        assert!(!scoreboard.get_objective("test").unwrap().has_display_slot());

        scoreboard.display_objective("test", ScoreboardPosition::Sidebar);
        assert!(scoreboard.get_objective("test").unwrap().has_display_slot());
    }

    // ==================== Complex Scenarios ====================

    #[test]
    fn test_multiple_objectives_and_teams() {
        let scoreboard = Scoreboard::new();

        // Create objectives
        scoreboard.register_objective("kills");
        scoreboard.register_objective("deaths");
        scoreboard.register_objective("money");

        // Create teams
        scoreboard.register_team("red");
        scoreboard.register_team("blue");

        // Add players to teams
        scoreboard.add_players_to_team("red", &["Player1".to_string(), "Player2".to_string()]);
        scoreboard.add_players_to_team("blue", &["Player3".to_string(), "Player4".to_string()]);

        // Set scores
        scoreboard.set_score("kills", "Player1", 10, None);
        scoreboard.set_score("kills", "Player3", 15, None);
        scoreboard.set_score("money", "Player1", 500, Some("$500".to_string()));

        // Display objectives
        scoreboard.display_objective("kills", ScoreboardPosition::Sidebar);
        scoreboard.display_objective("money", ScoreboardPosition::PlayerList);

        // Verify everything
        assert_eq!(
            scoreboard.get_display_objective(ScoreboardPosition::Sidebar),
            Some("kills".to_string())
        );
        assert_eq!(
            scoreboard.get_player_team("Player1"),
            Some("red".to_string())
        );
        let kills = scoreboard.get_objective("kills").unwrap();
        assert_eq!(kills.scores.len(), 2);
    }

    #[test]
    fn test_duplicate_player_add_does_not_duplicate() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        let team = scoreboard.get_team("red").unwrap();
        assert_eq!(team.members.len(), 1);
    }

    // ==================== get_team_for / is_team_visible_for Tests ====================
    // Covers infrastructure added for GeyserMC/Geyser@ca842a226 ("Improve nametag /
    // custom name display translation") - Entity.setNametag()/updateNametag() need to look
    // up a member's team, and LivingEntity.updateNametag() needs Team.isVisibleFor().

    #[test]
    fn test_get_team_for_member() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        let team = scoreboard.get_team_for("Player1").expect("Player1 is on team red");
        assert_eq!(team.name, "red");
    }

    #[test]
    fn test_get_team_for_non_member_is_none() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Player1".to_string()]);

        assert!(scoreboard.get_team_for("Player2").is_none());
        assert!(scoreboard.get_team_for("some-entity-uuid").is_none());
    }

    #[test]
    fn test_get_team_for_works_with_entity_uuid_identifiers() {
        // Non-player entities use their UUID string as the team identifier
        // (Entity.teamIdentifier()), not just player usernames.
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("mobs");
        scoreboard.add_players_to_team("mobs", &["11111111-1111-1111-1111-111111111111".to_string()]);

        let team = scoreboard
            .get_team_for("11111111-1111-1111-1111-111111111111")
            .expect("entity UUID is on team mobs");
        assert_eq!(team.name, "mobs");
    }

    #[test]
    fn test_is_team_visible_for_always() {
        let scoreboard = Scoreboard::new();
        let mut team = Team::new("red".to_string());
        team.name_tag_visibility = NameTagVisibility::Always;
        assert!(scoreboard.is_team_visible_for(&team, "Anyone"));
    }

    #[test]
    fn test_is_team_visible_for_never() {
        let scoreboard = Scoreboard::new();
        let mut team = Team::new("red".to_string());
        team.name_tag_visibility = NameTagVisibility::Never;
        assert!(!scoreboard.is_team_visible_for(&team, "Anyone"));
    }

    #[test]
    fn test_is_team_visible_for_hide_for_own_team() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.add_players_to_team("red", &["Viewer".to_string()]);
        scoreboard.update_team("red", |team| {
            team.name_tag_visibility = NameTagVisibility::HideForOwnTeam;
        });
        let team = scoreboard.get_team("red").unwrap();

        // Viewer is on the team: hidden from themselves
        assert!(!scoreboard.is_team_visible_for(&team, "Viewer"));
        // A player not on the team: visible
        assert!(scoreboard.is_team_visible_for(&team, "Outsider"));
    }

    #[test]
    fn test_is_team_visible_for_hide_for_other_teams() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_team("red");
        scoreboard.register_team("blue");
        scoreboard.add_players_to_team("blue", &["Viewer".to_string()]);
        scoreboard.update_team("red", |team| {
            team.name_tag_visibility = NameTagVisibility::HideForOtherTeams;
        });
        let red = scoreboard.get_team("red").unwrap();

        // Viewer is on a *different* team: hidden
        assert!(!scoreboard.is_team_visible_for(&red, "Viewer"));
        // A player on no team at all: visible (matches Java: `team == null || team == this`)
        assert!(scoreboard.is_team_visible_for(&red, "NoTeamPlayer"));

        // Now put the viewer on the *same* team as the one being displayed
        scoreboard.add_players_to_team("red", &["Viewer".to_string()]);
        let red = scoreboard.get_team("red").unwrap();
        assert!(scoreboard.is_team_visible_for(&red, "Viewer"));
    }

    // ==================== Team.format_display_name / chat_color_for Tests ====================

    #[test]
    fn test_format_display_name_with_color() {
        let mut team = Team::new("red".to_string());
        team.prefix = "[RED] ".to_string();
        team.suffix = "".to_string();
        team.color = 12; // Red -> §c

        // chatColor + prefix + reset + chatColor + score + reset + chatColor + suffix
        assert_eq!(
            team.format_display_name("Steve"),
            "§c[RED] §r§cSteve§r§c"
        );
    }

    #[test]
    fn test_format_display_name_reset_color_omits_color_codes_but_keeps_resets() {
        // TeamColor.RESET (21, the default/no color) must still wrap prefix/score/suffix in
        // reset codes - it just omits the (redundant) leading color code itself. This matches
        // Java's Team.displayName(): `chatColor` becomes "" but the `§r` separators remain.
        let mut team = Team::new("red".to_string());
        team.prefix = "[RED] ".to_string();
        team.suffix = "!".to_string();
        team.color = 21; // Reset

        assert_eq!(team.format_display_name("Steve"), "[RED] §rSteve§r!");
    }

    #[test]
    fn test_format_display_name_no_prefix_suffix() {
        // Team::new() defaults to color 15 (White), not TeamColor.RESET.
        let mut team = Team::new("plain".to_string());
        team.color = 21; // Reset
        assert_eq!(team.format_display_name("Steve"), "§rSteve§r");
    }

    #[test]
    fn test_chat_color_for_matches_java_ordinals() {
        // Ordinals match TeamColor: BLACK=0 .. WHITE=15, OBFUSCATED=16, BOLD=17,
        // STRIKETHROUGH=18, UNDERLINED=19, ITALIC=20, RESET=21.
        assert_eq!(chat_color_for(0), "§0"); // Black
        assert_eq!(chat_color_for(1), "§1"); // Dark blue
        assert_eq!(chat_color_for(4), "§4"); // Dark red
        assert_eq!(chat_color_for(6), "§6"); // Gold
        assert_eq!(chat_color_for(10), "§a"); // Green
        assert_eq!(chat_color_for(12), "§c"); // Red
        assert_eq!(chat_color_for(15), "§f"); // White
        assert_eq!(chat_color_for(16), "§k"); // Obfuscated
        assert_eq!(chat_color_for(17), "§l"); // Bold
        assert_eq!(chat_color_for(18), ""); // Strikethrough - unsupported on Bedrock
        assert_eq!(chat_color_for(19), ""); // Underlined - unsupported on Bedrock
        assert_eq!(chat_color_for(20), "§o"); // Italic
        assert_eq!(chat_color_for(21), "§r"); // Reset
    }
}
