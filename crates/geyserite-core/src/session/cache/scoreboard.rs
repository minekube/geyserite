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
    /// The text that is shown instead of the scores, if any
    pub fixed_format: Option<String>,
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
            fixed_format: None,
            display_slot: None,
            scores: HashMap::new(),
        }
    }

    pub fn update_properties(&mut self, display_name: String, render_type: ObjectiveRenderType, fixed_format: Option<String>) {
        self.display_name = display_name;
        self.render_type = render_type;
        self.fixed_format = fixed_format;
    }

    pub fn set_score(&mut self, id: i64, owner: String, value: i32, display: Option<String>, fixed_format: Option<String>) {
        self.scores.insert(
            owner.clone(),
            Score {
                id,
                owner,
                value,
                display,
                fixed_format,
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
    /// Stable scoreboard ID for this entry, assigned once when the score is first created
    /// and reused across value updates. Bedrock's `SetScorePacket` upserts by this ID; if it
    /// changed on every send (e.g. from recomputing a positional index each time), the client
    /// would treat the same player's score as a brand new row and never clean up the old one.
    pub id: i64,
    /// Score owner (player name or entity name)
    pub owner: String,
    /// Score value
    pub value: i32,
    /// Custom display text
    pub display: Option<String>,
    /// The text that is shown instead of the value, if any
    pub fixed_format: Option<String>,
}

/// A team
///
/// Java's `Team` dropped its `name`/display-name field entirely at
/// GeyserMC/Geyser@67106f0a6's batch - it was never read for any Bedrock-visible behavior
/// (only `prefix`/`suffix`/`color`, via `formatDisplayName`, are). This port never had a
/// live use for it either, so the field is intentionally not carried here.
#[derive(Debug, Clone)]
pub struct Team {
    /// Team name (identifier)
    pub name: String,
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
    /// Score IDs last sent to Bedrock for each rendered display slot, used to diff out
    /// entries that disappeared so an explicit `SetScorePacket` remove can be sent for them.
    last_sent_score_ids: RwLock<HashMap<ScoreboardPosition, Vec<i64>>>,
    /// Name of the objective last rendered in each display slot. Ported from:
    /// `Scoreboard.lastDisplayedSidebarId` (GeyserMC/Geyser@67106f0a6, "Fix: Sidebar scores not
    /// being re-sent after removal", #6614), generalized to every slot this port renders. When a
    /// slot's underlying objective changes or is cleared, the old objective's rows must be
    /// explicitly removed - Bedrock does not clear them on its own just because a new
    /// `SetDisplayObjectivePacket` was sent, or because a later update omits the slot entirely.
    last_displayed_objective: RwLock<HashMap<ScoreboardPosition, String>>,
}

impl Scoreboard {
    pub fn new() -> Self {
        Self {
            next_id: AtomicI64::new(0),
            objectives: RwLock::new(HashMap::new()),
            display_slots: RwLock::new(HashMap::new()),
            teams: RwLock::new(HashMap::new()),
            player_to_team: RwLock::new(HashMap::new()),
            last_sent_score_ids: RwLock::new(HashMap::new()),
            last_displayed_objective: RwLock::new(HashMap::new()),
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

    /// Set a score. Reuses the entry's existing stable ID if it was already present, so
    /// resending it to Bedrock upserts the same row rather than creating a duplicate.
    pub fn set_score(&self, objective: &str, owner: &str, value: i32, display: Option<String>, fixed_format: Option<String>) {
        let mut objectives = self.objectives.write();
        if let Some(obj) = objectives.get_mut(objective) {
            let id = obj.scores.get(owner).map(|s| s.id).unwrap_or_else(|| self.next_id());
            obj.set_score(id, owner.to_string(), value, display, fixed_format);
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

    /// The names of all teams, sorted.
    ///
    /// Ported from: `Scoreboard.getTeamNames()`.
    pub fn team_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.teams.read().keys().cloned().collect();
        names.sort_unstable();
        names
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
        use bedrock_protocol_rs::packet::{ScoreInfo, SetDisplayObjectivePacket};

        let objectives = self.objectives.read();
        let display_slots = self.display_slots.read();

        for position in [
            ScoreboardPosition::Sidebar,
            ScoreboardPosition::PlayerList,
            ScoreboardPosition::BelowName,
        ] {
            let current = display_slots
                .get(&position)
                .and_then(|name| objectives.get(name).map(|obj| (name, obj)));

            // If the slot's underlying objective changed or was cleared, the old objective's
            // rows are not implicitly cleared by Bedrock - remove them explicitly first.
            // Matches GeyserMC/Geyser@67106f0a6 ("Fix: Sidebar scores not being re-sent after
            // removal", #6614), generalized to every slot instead of just the sidebar.
            self.sync_displayed_objective(session, position, current.map(|(name, _)| name.as_str()));

            let Some((obj_name, objective)) = current else {
                continue;
            };

            let display_packet = match position {
                ScoreboardPosition::Sidebar => SetDisplayObjectivePacket::new(
                    "sidebar",
                    &objective.name,
                    &objective.display_name,
                    "dummy",
                    1, // Descending sort order
                ),
                ScoreboardPosition::PlayerList => {
                    SetDisplayObjectivePacket::list(&objective.name, &objective.display_name)
                }
                ScoreboardPosition::BelowName => {
                    SetDisplayObjectivePacket::below_name(&objective.name, &objective.display_name)
                }
                ScoreboardPosition::TeamSidebar(_) => continue,
            };
            session.send_packet(&display_packet);

            self.send_scores_with_diff(
                session,
                position,
                objective,
                objective.scores.values().map(|score| {
                    ScoreInfo::for_fake(
                        score.id,
                        objective.name.clone(),
                        score.value,
                        self.score_name(objective, score),
                    )
                }),
            );

            tracing::trace!("Sent scoreboard update for {:?}: {}", position, obj_name);
        }
    }

    /// What the sidebar shows for a score
    ///
    /// Ported from: `SidebarDisplayScore.update`
    fn score_name(&self, objective: &Objective, score: &Score) -> String {
        let mut name = score.display.as_ref().unwrap_or(&score.owner).clone();
        if let Some(team) = self.get_team_for(&score.owner) {
            name = team.format_display_name(&name);
        }
        if let Some(text) = score.fixed_format.as_ref().or(objective.fixed_format.as_ref()) {
            name.push_str(" §r");
            name.push_str(text);
        }
        name
    }

    /// Removes a display slot's previous objective from Bedrock when it changed or was cleared,
    /// and updates the tracked "last displayed" state for the slot.
    fn sync_displayed_objective(
        &self,
        session: &GeyserSession,
        position: ScoreboardPosition,
        current_name: Option<&str>,
    ) {
        use bedrock_protocol_rs::packet::RemoveObjectivePacket;

        let mut last_displayed = self.last_displayed_objective.write();
        let previous = last_displayed.get(&position).cloned();

        if previous.as_deref() == current_name {
            return;
        }

        if let Some(old_name) = previous {
            session.send_packet(&RemoveObjectivePacket::new(&old_name));
        }
        self.last_sent_score_ids.write().remove(&position);

        match current_name {
            Some(name) => {
                last_displayed.insert(position, name.to_string());
            }
            None => {
                last_displayed.remove(&position);
            }
        }
    }

    /// Sends the current scores for a display slot, then diffs against the IDs last sent for
    /// that slot and explicitly removes any that disappeared (e.g. a player left the scoreboard
    /// or its score was reset). Bedrock's `SetScorePacket` only ever upserts by ID - it never
    /// implicitly drops a row just because a later packet omits it - so without this diff, a
    /// removed score would remain stuck on the client's screen forever.
    fn send_scores_with_diff(
        &self,
        session: &GeyserSession,
        position: ScoreboardPosition,
        objective: &Objective,
        entries: impl Iterator<Item = bedrock_protocol_rs::packet::ScoreInfo>,
    ) {
        use bedrock_protocol_rs::packet::{ScoreInfo, SetScorePacket};

        let score_entries: Vec<ScoreInfo> = entries.collect();
        let current_ids: Vec<i64> = score_entries.iter().map(|s| s.scoreboard_id).collect();

        if !score_entries.is_empty() {
            session.send_packet(&SetScorePacket::set(score_entries));
        }

        let mut last_sent = self.last_sent_score_ids.write();
        let previous_ids = last_sent.insert(position, current_ids.clone());

        let removed_ids = diff_removed_ids(previous_ids, &current_ids);
        if !removed_ids.is_empty() {
            let removed: Vec<ScoreInfo> = removed_ids
                .into_iter()
                .map(|id| ScoreInfo::for_removal(id, objective.name.clone(), 0))
                .collect();
            session.send_packet(&SetScorePacket::remove(removed));
        }
    }

    /// Clear all scoreboard data
    pub fn clear(&self) {
        self.objectives.write().clear();
        self.display_slots.write().clear();
        self.teams.write().clear();
        self.player_to_team.write().clear();
        self.last_sent_score_ids.write().clear();
        self.last_displayed_objective.write().clear();
    }

    /// Reset the scoreboard (same as clear)
    ///
    /// Used during configuration phase transition to prepare for new scoreboard data.
    pub fn reset(&self) {
        self.clear();
    }
}

/// Computes which previously-sent score IDs are no longer present in the current set, and so
/// need an explicit `SetScorePacket` remove sent for them. Pulled out as a pure function so the
/// diffing logic itself is directly testable without a `GeyserSession`.
fn diff_removed_ids(previous_ids: Option<Vec<i64>>, current_ids: &[i64]) -> Vec<i64> {
    match previous_ids {
        Some(previous) => previous
            .into_iter()
            .filter(|id| !current_ids.contains(id))
            .collect(),
        None => Vec::new(),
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
            obj.update_properties("Test Objective".to_string(), ObjectiveRenderType::Hearts, None);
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
        scoreboard.set_score("kills", "Player1", 10, None, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
    }

    #[test]
    fn test_set_score_with_display() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("money");
        scoreboard.set_score("money", "Player1", 100, Some("$100".to_string()), None);

        let obj = scoreboard.get_objective("money").unwrap();
        let score = obj.scores.get("Player1").unwrap();
        assert_eq!(score.value, 100);
        assert_eq!(score.display, Some("$100".to_string()));
    }

    #[test]
    fn test_score_update() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 5, None, None);
        scoreboard.set_score("kills", "Player1", 10, None, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_eq!(obj.scores.get("Player1").unwrap().value, 10);
    }

    #[test]
    fn test_reset_score_specific_objective() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.register_objective("deaths");
        scoreboard.set_score("kills", "Player1", 10, None, None);
        scoreboard.set_score("deaths", "Player1", 5, None, None);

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
        scoreboard.set_score("kills", "Player1", 10, None, None);
        scoreboard.set_score("deaths", "Player1", 5, None, None);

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
        scoreboard.set_score("kills", "Player1", 10, None, None);
        scoreboard.set_score("kills", "Player2", 7, None, None);
        scoreboard.set_score("kills", "Player3", 15, None, None);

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
            team.prefix = "§6[T] §r".to_string();
            team.suffix = "".to_string();
            team.color = 6; // Gold
            team.name_tag_visibility = NameTagVisibility::HideForOtherTeams;
        });

        let team = scoreboard.get_team("test").unwrap();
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
        scoreboard.set_score("test", "Player1", 10, None, None);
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
        scoreboard.set_score("kills", "Player1", 10, None, None);
        scoreboard.set_score("kills", "Player3", 15, None, None);
        scoreboard.set_score("money", "Player1", 500, Some("$500".to_string()), None);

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

    // ==================== Stable score ID Tests ====================
    // Covers infrastructure added for GeyserMC/Geyser@67106f0a6 ("Fix: Sidebar scores not being
    // re-sent after removal", #6614): a score's Bedrock scoreboard ID must stay stable across
    // value updates, or the client sees each update as a brand new row and never cleans up the
    // old one.

    #[test]
    fn test_score_id_stable_across_value_updates() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 5, None, None);
        let id1 = scoreboard.get_objective("kills").unwrap().scores["Player1"].id;

        scoreboard.set_score("kills", "Player1", 10, None, None);
        let id2 = scoreboard.get_objective("kills").unwrap().scores["Player1"].id;

        assert_eq!(id1, id2, "updating a score's value must not change its stable ID");
    }

    #[test]
    fn test_score_ids_unique_per_owner() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.set_score("kills", "Player1", 5, None, None);
        scoreboard.set_score("kills", "Player2", 7, None, None);

        let obj = scoreboard.get_objective("kills").unwrap();
        assert_ne!(obj.scores["Player1"].id, obj.scores["Player2"].id);
    }

    // ==================== diff_removed_ids Tests ====================

    #[test]
    fn test_diff_removed_ids_no_previous_state() {
        assert_eq!(diff_removed_ids(None, &[1, 2, 3]), Vec::<i64>::new());
    }

    #[test]
    fn test_diff_removed_ids_detects_disappeared_entries() {
        let removed = diff_removed_ids(Some(vec![1, 2, 3]), &[1, 3]);
        assert_eq!(removed, vec![2]);
    }

    #[test]
    fn test_diff_removed_ids_all_present_is_empty() {
        let removed = diff_removed_ids(Some(vec![1, 2]), &[1, 2, 3]);
        assert!(removed.is_empty());
    }

    #[test]
    fn test_diff_removed_ids_all_removed() {
        let removed = diff_removed_ids(Some(vec![1, 2, 3]), &[]);
        assert_eq!(removed, vec![1, 2, 3]);
    }

    #[test]
    fn a_score_is_shown_with_its_team_and_format() {
        let scoreboard = Scoreboard::new();
        scoreboard.register_objective("kills");
        scoreboard.register_team("red");
        scoreboard.update_team("red", |team| {
            team.prefix = "[R] ".to_string();
            team.color = 12;
        });
        scoreboard.add_players_to_team("red", &["Steve".to_string()]);
        let name = |display: Option<&str>, format: Option<&str>| {
            let [display, format] = [display, format].map(|text| text.map(str::to_string));
            scoreboard.set_score("kills", "Steve", 1, display, format);
            let objective = scoreboard.get_objective("kills").unwrap();
            scoreboard.score_name(&objective, &objective.scores["Steve"])
        };
        assert_eq!(name(None, None), "§c[R] §r§cSteve§r§c");
        scoreboard.update_objective("kills", |objective| objective.fixed_format = Some("all".to_string()));
        assert_eq!(name(Some("Boss"), None), "§c[R] §r§cBoss§r§c §rall");
        assert_eq!(name(Some("Boss"), Some("one")), "§c[R] §r§cBoss§r§c §rone");
    }
}
