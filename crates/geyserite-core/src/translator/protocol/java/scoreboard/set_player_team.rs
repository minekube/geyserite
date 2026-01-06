//! Java set player team translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//!
//! This translator handles team creation, updates, and member management.

use crate::session::cache::{CollisionRule, NameTagVisibility};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Team action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamAction {
    /// Create a new team
    Create,
    /// Remove a team
    Remove,
    /// Update team properties
    Update,
    /// Add players to team
    AddPlayer,
    /// Remove players from team
    RemovePlayer,
}

impl TeamAction {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => TeamAction::Create,
            1 => TeamAction::Remove,
            2 => TeamAction::Update,
            3 => TeamAction::AddPlayer,
            4 => TeamAction::RemovePlayer,
            _ => TeamAction::Create,
        }
    }
}

/// Java set player team packet
#[derive(Debug, Clone)]
pub struct ClientboundSetPlayerTeamPacket {
    /// Team name (identifier)
    pub team_name: String,
    /// Action to perform
    pub action: TeamAction,
    /// Display name (for Create/Update)
    pub display_name: Option<String>,
    /// Prefix for player names (for Create/Update)
    pub prefix: Option<String>,
    /// Suffix for player names (for Create/Update)
    pub suffix: Option<String>,
    /// Name tag visibility rule (for Create/Update)
    pub name_tag_visibility: Option<NameTagVisibility>,
    /// Collision rule (for Create/Update)
    pub collision_rule: Option<CollisionRule>,
    /// Team color (for Create/Update)
    pub color: Option<i32>,
    /// Players to add/remove (for Create/AddPlayer/RemovePlayer)
    pub players: Vec<String>,
}

/// Translator for Java set player team packets
pub struct JavaSetPlayerTeamTranslator;

impl PacketTranslator<ClientboundSetPlayerTeamPacket> for JavaSetPlayerTeamTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerTeamPacket) {
        tracing::debug!(
            "Team packet {} {:?} players={:?}",
            packet.team_name,
            packet.action,
            packet.players
        );

        // Skip empty player lists for add/remove actions
        if (packet.action == TeamAction::AddPlayer || packet.action == TeamAction::RemovePlayer)
            && packet.players.is_empty()
        {
            return;
        }

        let scoreboard = session.scoreboard();

        match packet.action {
            TeamAction::Create => {
                // Register the new team
                if !scoreboard.register_team(&packet.team_name) {
                    tracing::warn!("Tried to register duplicate team: {}", packet.team_name);
                    return;
                }

                // Update properties
                scoreboard.update_team(&packet.team_name, |team| {
                    if let Some(ref display_name) = packet.display_name {
                        team.display_name = display_name.clone();
                    }
                    if let Some(ref prefix) = packet.prefix {
                        team.prefix = prefix.clone();
                    }
                    if let Some(ref suffix) = packet.suffix {
                        team.suffix = suffix.clone();
                    }
                    if let Some(visibility) = packet.name_tag_visibility {
                        team.name_tag_visibility = visibility;
                    }
                    if let Some(collision) = packet.collision_rule {
                        team.collision_rule = collision;
                    }
                    if let Some(color) = packet.color {
                        team.color = color;
                    }
                });

                // Add initial members
                if !packet.players.is_empty() {
                    scoreboard.add_players_to_team(&packet.team_name, &packet.players);
                }
            }
            TeamAction::Update => {
                if scoreboard.get_team(&packet.team_name).is_none() {
                    tracing::debug!(
                        "Tried to update non-existent team: {}",
                        packet.team_name
                    );
                    return;
                }

                scoreboard.update_team(&packet.team_name, |team| {
                    if let Some(ref display_name) = packet.display_name {
                        team.display_name = display_name.clone();
                    }
                    if let Some(ref prefix) = packet.prefix {
                        team.prefix = prefix.clone();
                    }
                    if let Some(ref suffix) = packet.suffix {
                        team.suffix = suffix.clone();
                    }
                    if let Some(visibility) = packet.name_tag_visibility {
                        team.name_tag_visibility = visibility;
                    }
                    if let Some(collision) = packet.collision_rule {
                        team.collision_rule = collision;
                    }
                    if let Some(color) = packet.color {
                        team.color = color;
                    }
                });
            }
            TeamAction::AddPlayer => {
                if scoreboard.get_team(&packet.team_name).is_none() {
                    tracing::debug!(
                        "Tried to add players to non-existent team: {}",
                        packet.team_name
                    );
                    return;
                }

                scoreboard.add_players_to_team(&packet.team_name, &packet.players);
            }
            TeamAction::RemovePlayer => {
                if scoreboard.get_team(&packet.team_name).is_none() {
                    tracing::debug!(
                        "Tried to remove players from non-existent team: {}",
                        packet.team_name
                    );
                    return;
                }

                scoreboard.remove_players_from_team(&packet.team_name, &packet.players);
            }
            TeamAction::Remove => {
                scoreboard.remove_team(&packet.team_name);
            }
        }

        // Trigger update to send packets to Bedrock client
        scoreboard.on_update(session);
    }
}

impl JavaSetPlayerTeamTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetPlayerTeamTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_team_action_from_id() {
        assert_eq!(TeamAction::from_id(0), TeamAction::Create);
        assert_eq!(TeamAction::from_id(1), TeamAction::Remove);
        assert_eq!(TeamAction::from_id(2), TeamAction::Update);
        assert_eq!(TeamAction::from_id(3), TeamAction::AddPlayer);
        assert_eq!(TeamAction::from_id(4), TeamAction::RemovePlayer);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetPlayerTeamPacket {
            team_name: "red".to_string(),
            action: TeamAction::Create,
            display_name: Some("Red Team".to_string()),
            prefix: Some("§c".to_string()),
            suffix: Some("§r".to_string()),
            name_tag_visibility: Some(NameTagVisibility::Always),
            collision_rule: Some(CollisionRule::Always),
            color: Some(12), // Red
            players: vec!["Player1".to_string(), "Player2".to_string()],
        };

        assert_eq!(packet.team_name, "red");
        assert_eq!(packet.action, TeamAction::Create);
        assert_eq!(packet.players.len(), 2);
    }

    #[test]
    fn test_add_player_packet() {
        let packet = ClientboundSetPlayerTeamPacket {
            team_name: "red".to_string(),
            action: TeamAction::AddPlayer,
            display_name: None,
            prefix: None,
            suffix: None,
            name_tag_visibility: None,
            collision_rule: None,
            color: None,
            players: vec!["NewPlayer".to_string()],
        };

        assert_eq!(packet.action, TeamAction::AddPlayer);
        assert_eq!(packet.players.len(), 1);
    }
}
