//! Java set player team translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//!
//! This translator handles team creation, updates, and member management.

use crate::entity::{Entity, OwnedNametagContext};
use crate::session::cache::{
    CollisionRule as CacheCollisionRule, NameTagVisibility as CacheNameTagVisibility,
};
use crate::session::GeyserSession;
use crate::translator::text::convert_message_raw;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{
    ClientboundSetPlayerTeamPacket, CollisionRule, NameTagVisibility, TeamAction, TeamColor,
};

/// Convert protocol NameTagVisibility to session cache NameTagVisibility
fn convert_name_tag_visibility(visibility: NameTagVisibility) -> CacheNameTagVisibility {
    match visibility {
        NameTagVisibility::Always => CacheNameTagVisibility::Always,
        NameTagVisibility::Never => CacheNameTagVisibility::Never,
        NameTagVisibility::HideForOtherTeams => CacheNameTagVisibility::HideForOtherTeams,
        NameTagVisibility::HideForOwnTeam => CacheNameTagVisibility::HideForOwnTeam,
    }
}

/// Convert protocol CollisionRule to session cache CollisionRule
fn convert_collision_rule(rule: CollisionRule) -> CacheCollisionRule {
    match rule {
        CollisionRule::Always => CacheCollisionRule::Always,
        CollisionRule::Never => CacheCollisionRule::Never,
        CollisionRule::PushOtherTeams => CacheCollisionRule::PushOtherTeams,
        CollisionRule::PushOwnTeam => CacheCollisionRule::PushOwnTeam,
    }
}

/// Translator for Java set player team packets
pub struct JavaSetPlayerTeamTranslator;

impl PacketTranslator<ClientboundSetPlayerTeamPacket> for JavaSetPlayerTeamTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerTeamPacket) {
        log_team_packet(packet.action, packet.team_name.len(), packet.players.len());

        // Skip empty player lists for add/remove actions
        if (packet.action == TeamAction::AddPlayer || packet.action == TeamAction::RemovePlayer)
            && packet.players.is_empty()
        {
            return;
        }

        let scoreboard = session.scoreboard();
        let locale = session.locale();

        // Scoreboard identifiers (player usernames, or entity UUID strings) whose nametag
        // needs recomputing as a result of this action. Ported from the union of Java's
        // `Team.addAddedEntities()`/`removeRemovedEntities()`/`updateEntities()`/`remove()` -
        // rather than maintaining a separate `managedEntities` cache per team (which risks
        // going stale), each affected identifier's nametag is recomputed from the live
        // scoreboard state, which is simpler and can't desync.
        let affected_identifiers: Vec<String>;

        match packet.action {
            TeamAction::Create => {
                // Register the new team
                if !scoreboard.register_team(&packet.team_name) {
                    log_team_lookup_failure("register duplicate", packet.team_name.len());
                    return;
                }

                // Update properties
                scoreboard.update_team(&packet.team_name, |team| {
                    // packet.display_name is intentionally unused: matches GeyserMC/Geyser@67106f0a6,
                    // which dropped Team's display-name field entirely since nothing ever read it.
                    if let Some(ref prefix) = packet.player_prefix {
                        team.prefix = convert_message_raw(prefix, &locale);
                    }
                    if let Some(ref suffix) = packet.player_suffix {
                        team.suffix = convert_message_raw(suffix, &locale);
                    }
                    if let Some(visibility) = packet.name_tag_visibility {
                        team.name_tag_visibility = convert_name_tag_visibility(visibility);
                    }
                    if let Some(collision) = packet.collision_rule {
                        team.collision_rule = convert_collision_rule(collision);
                    }
                    if let Some(color) = packet.color {
                        team.color = color as i32;
                    }
                });

                // Add initial members
                if !packet.players.is_empty() {
                    scoreboard.add_players_to_team(&packet.team_name, &packet.players);
                }
                affected_identifiers = packet.players.clone();
            }
            TeamAction::Update => {
                let Some(team) = scoreboard.get_team(&packet.team_name) else {
                    log_team_lookup_failure("update missing", packet.team_name.len());
                    return;
                };

                scoreboard.update_team(&packet.team_name, |team| {
                    // packet.display_name is intentionally unused: matches GeyserMC/Geyser@67106f0a6,
                    // which dropped Team's display-name field entirely since nothing ever read it.
                    if let Some(ref prefix) = packet.player_prefix {
                        team.prefix = convert_message_raw(prefix, &locale);
                    }
                    if let Some(ref suffix) = packet.player_suffix {
                        team.suffix = convert_message_raw(suffix, &locale);
                    }
                    if let Some(visibility) = packet.name_tag_visibility {
                        team.name_tag_visibility = convert_name_tag_visibility(visibility);
                    }
                    if let Some(collision) = packet.collision_rule {
                        team.collision_rule = convert_collision_rule(collision);
                    }
                    if let Some(color) = packet.color {
                        team.color = color as i32;
                    }
                });
                // Membership is unchanged by an Update action - refresh every current member.
                affected_identifiers = team.members.clone();
            }
            TeamAction::AddPlayer => {
                if scoreboard.get_team(&packet.team_name).is_none() {
                    log_team_lookup_failure("add players to missing", packet.team_name.len());
                    return;
                }

                scoreboard.add_players_to_team(&packet.team_name, &packet.players);
                affected_identifiers = packet.players.clone();
            }
            TeamAction::RemovePlayer => {
                if scoreboard.get_team(&packet.team_name).is_none() {
                    log_team_lookup_failure("remove players from missing", packet.team_name.len());
                    return;
                }

                scoreboard.remove_players_from_team(&packet.team_name, &packet.players);
                affected_identifiers = packet.players.clone();
            }
            TeamAction::Remove => {
                // Capture members before the team disappears - their nametags need to fall
                // back to non-team-styled once the team no longer exists.
                affected_identifiers = scoreboard
                    .get_team(&packet.team_name)
                    .map(|team| team.members.clone())
                    .unwrap_or_default();
                scoreboard.remove_team(&packet.team_name);
            }
        }

        // Trigger update to send packets to Bedrock client
        scoreboard.on_update(session);

        refresh_nametags_after_team_change(session, &affected_identifiers);
    }
}

/// Team names and members are server-controlled player identifiers. Log only bounded metadata.
pub(crate) fn log_team_packet(action: impl Debug, team_name_len: usize, player_count: usize) {
    tracing::debug!(
        "Team packet action={action:?} team_name_len={team_name_len} player_count={player_count}"
    );
}

pub(crate) fn log_team_lookup_failure(operation: &str, team_name_len: usize) {
    tracing::debug!("Team {operation} failed (team_name_len={team_name_len})");
}

/// Recomputes and re-sends nametags for every entity affected by a team change.
///
/// Ported from: Java's `Team.addAddedEntities()`/`removeRemovedEntities()`/`updateEntities()`/
/// `remove()`, all of which end with `entity.updateNametag(team); entity.updateBedrockMetadata();`
/// for their respective set of affected entities - and all of which special-case the local
/// session player being a member: since team visibility rules (`HideForOtherTeams`/
/// `HideForOwnTeam`) are evaluated relative to the *viewer's* own team membership, a change to
/// the viewer's own team can change what's visible for every other entity, not just the ones
/// directly added/removed/updated (`Team.refreshAllEntities()`).
fn refresh_nametags_after_team_change(session: &GeyserSession, affected_identifiers: &[String]) {
    let local_username = session.username();
    if affected_identifiers.iter().any(|id| *id == local_username) {
        refresh_all_nametags(session);
    } else {
        refresh_nametags_for_identifiers(session, affected_identifiers);
    }
}

/// Recomputes and re-sends the nametag for every currently-spawned entity whose team
/// identifier is one of `identifiers`.
fn refresh_nametags_for_identifiers(session: &GeyserSession, identifiers: &[String]) {
    if identifiers.is_empty() {
        return;
    }
    let owned_ctx = OwnedNametagContext::for_session(session);
    let ctx = owned_ctx.as_context(session.scoreboard());

    for entity in session.entity_cache().read().all_entities() {
        let Some(identifier) = entity.team_identifier() else {
            continue;
        };
        if !identifiers.iter().any(|id| *id == identifier) {
            continue;
        }
        let team = session.scoreboard().get_team_for(&identifier);
        entity.update_nametag(team.as_ref(), &ctx);
        send_dirty_metadata(session, entity.as_ref());
    }
}

/// Recomputes and re-sends the nametag for every currently-spawned entity.
///
/// Ported from: Java's `Team.refreshAllEntities()`.
fn refresh_all_nametags(session: &GeyserSession) {
    let owned_ctx = OwnedNametagContext::for_session(session);
    let ctx = owned_ctx.as_context(session.scoreboard());

    for entity in session.entity_cache().read().all_entities() {
        let team = entity
            .team_identifier()
            .and_then(|identifier| session.scoreboard().get_team_for(&identifier));
        entity.update_nametag(team.as_ref(), &ctx);
        send_dirty_metadata(session, entity.as_ref());
    }
}

/// Sends any pending dirty entity data for `entity` to the Bedrock client.
///
/// Ported from: Java's `Entity.updateBedrockMetadata()`.
fn send_dirty_metadata(session: &GeyserSession, entity: &dyn Entity) {
    use bedrock_protocol_rs::packet::{EntityProperties, SetEntityDataPacket};

    let metadata = entity.base().build_dirty_entity_data();
    if !metadata.entries.is_empty() || metadata.flags != 0 {
        let packet = SetEntityDataPacket {
            runtime_entity_id: entity.geyser_id(),
            metadata,
            tick: 0,
            properties: EntityProperties::default(),
        };
        session.send_packet(&packet);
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
        assert_eq!(TeamAction::from_id(0), Some(TeamAction::Create));
        assert_eq!(TeamAction::from_id(1), Some(TeamAction::Remove));
        assert_eq!(TeamAction::from_id(2), Some(TeamAction::Update));
        assert_eq!(TeamAction::from_id(3), Some(TeamAction::AddPlayer));
        assert_eq!(TeamAction::from_id(4), Some(TeamAction::RemovePlayer));
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetPlayerTeamPacket {
            team_name: "red".to_string(),
            action: TeamAction::Create,
            display_name: Some("Red Team".to_string()),
            player_prefix: Some("§c".to_string()),
            player_suffix: Some("§r".to_string()),
            friendly_fire: false,
            see_friendly_invisibles: true,
            name_tag_visibility: Some(NameTagVisibility::Always),
            collision_rule: Some(CollisionRule::Always),
            color: Some(TeamColor::Red),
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
            player_prefix: None,
            player_suffix: None,
            friendly_fire: false,
            see_friendly_invisibles: false,
            name_tag_visibility: None,
            collision_rule: None,
            color: None,
            players: vec!["NewPlayer".to_string()],
        };

        assert_eq!(packet.action, TeamAction::AddPlayer);
        assert_eq!(packet.players.len(), 1);
    }

    #[test]
    fn test_visibility_conversion() {
        assert_eq!(
            convert_name_tag_visibility(NameTagVisibility::Always),
            CacheNameTagVisibility::Always
        );
        assert_eq!(
            convert_name_tag_visibility(NameTagVisibility::Never),
            CacheNameTagVisibility::Never
        );
        assert_eq!(
            convert_name_tag_visibility(NameTagVisibility::HideForOtherTeams),
            CacheNameTagVisibility::HideForOtherTeams
        );
    }

    #[test]
    fn test_collision_rule_conversion() {
        assert_eq!(
            convert_collision_rule(CollisionRule::Always),
            CacheCollisionRule::Always
        );
        assert_eq!(
            convert_collision_rule(CollisionRule::Never),
            CacheCollisionRule::Never
        );
    }
}
