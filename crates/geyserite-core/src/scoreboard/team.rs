//! Scoreboard team implementation
//!
//! Ported from: org/geysermc/geyser/scoreboard/Team.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Team.java

use std::collections::HashSet;

/// Name tag visibility options
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/scoreboard/NameTagVisibility.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NameTagVisibility {
    #[default]
    Always,
    HideForOtherTeams,
    HideForOwnTeam,
    Never,
}

/// Team color options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamColor {
    Black,
    DarkBlue,
    DarkGreen,
    DarkAqua,
    DarkRed,
    DarkPurple,
    Gold,
    Gray,
    DarkGray,
    Blue,
    Green,
    Aqua,
    Red,
    LightPurple,
    Yellow,
    White,
    Obfuscated,
    Bold,
    Strikethrough,
    Underlined,
    Italic,
    Reset,
}

/// Default last update value
pub const LAST_UPDATE_DEFAULT: i64 = -1;
/// Last update value indicating removal
const LAST_UPDATE_REMOVE: i64 = -2;

/// Scoreboard team
///
/// Ported from: org/geysermc/geyser/scoreboard/Team.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Team.java
#[derive(Debug, Clone, PartialEq)]
pub struct Team {
    /// Team ID
    id: String,
    /// Entity names in this team
    entities: HashSet<String>,
    /// Name tag visibility
    name_tag_visibility: NameTagVisibility,
    /// Team color
    color: Option<TeamColor>,
    /// Team display name
    name: String,
    /// Team prefix
    prefix: String,
    /// Team suffix
    suffix: String,
    /// Last update timestamp
    last_update: i64,
}

impl Team {
    /// Create a new team
    pub fn new(
        id: impl Into<String>,
        players: &[String],
        name: impl Into<String>,
        prefix: impl Into<String>,
        suffix: impl Into<String>,
        visibility: NameTagVisibility,
        color: Option<TeamColor>,
    ) -> Self {
        let mut team = Self {
            id: id.into(),
            entities: HashSet::new(),
            name_tag_visibility: visibility,
            color,
            name: name.into(),
            prefix: prefix.into(),
            suffix: suffix.into(),
            last_update: LAST_UPDATE_DEFAULT,
        };
        
        for player in players {
            team.entities.insert(player.clone());
        }
        
        team
    }

    /// Get the team ID
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Get the team name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the team prefix
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Get the team suffix
    pub fn suffix(&self) -> &str {
        &self.suffix
    }

    /// Get the team color
    pub fn color(&self) -> Option<TeamColor> {
        self.color
    }

    /// Get the name tag visibility
    pub fn name_tag_visibility(&self) -> NameTagVisibility {
        self.name_tag_visibility
    }

    /// Get the entities in this team
    pub fn entities(&self) -> &HashSet<String> {
        &self.entities
    }

    /// Add entities to the team
    pub fn add_entities(&mut self, names: &[String]) {
        for name in names {
            self.entities.insert(name.clone());
        }
        self.last_update = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
    }

    /// Remove entities from the team
    pub fn remove_entities(&mut self, names: &[String]) {
        for name in names {
            self.entities.remove(name);
        }
    }

    /// Check if an entity is in this team
    pub fn has_entity(&self, name: &str) -> bool {
        self.entities.contains(name)
    }

    /// Update team properties
    pub fn update_properties(
        &mut self,
        name: impl Into<String>,
        prefix: impl Into<String>,
        suffix: impl Into<String>,
        visibility: NameTagVisibility,
        color: Option<TeamColor>,
    ) {
        self.name = name.into();
        self.prefix = prefix.into();
        self.suffix = suffix.into();
        self.name_tag_visibility = visibility;
        self.color = color;
        self.last_update = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
    }

    /// Mark team as removed
    pub fn mark_removed(&mut self) {
        self.last_update = LAST_UPDATE_REMOVE;
    }

    /// Check if team is marked for removal
    pub fn is_removed(&self) -> bool {
        self.last_update == LAST_UPDATE_REMOVE
    }

    /// Get the last update timestamp
    pub fn last_update(&self) -> i64 {
        self.last_update
    }

    /// Format a player name with team prefix and suffix
    pub fn display_name(&self, player_name: &str) -> String {
        format!("{}{}{}", self.prefix, player_name, self.suffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_team_creation() {
        let team = Team::new(
            "red_team",
            &["player1".to_string(), "player2".to_string()],
            "Red Team",
            "[RED] ",
            "",
            NameTagVisibility::Always,
            Some(TeamColor::Red),
        );

        assert_eq!(team.id(), "red_team");
        assert_eq!(team.name(), "Red Team");
        assert!(team.has_entity("player1"));
        assert!(team.has_entity("player2"));
        assert!(!team.has_entity("player3"));
    }

    #[test]
    fn test_team_entities() {
        let mut team = Team::new(
            "test",
            &[],
            "Test",
            "",
            "",
            NameTagVisibility::Always,
            None,
        );

        team.add_entities(&["player1".to_string()]);
        assert!(team.has_entity("player1"));

        team.remove_entities(&["player1".to_string()]);
        assert!(!team.has_entity("player1"));
    }
}
