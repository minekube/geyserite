//! Java set player team translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetPlayerTeamTranslator.java
//!
//! This translator handles team creation, updates, and member management.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{
    ClientboundSetPlayerTeamPacket, CollisionRule, NameTagVisibility, TeamAction, TeamColor,
};

/// Translator for Java set player team packets
pub struct JavaSetPlayerTeamTranslator;

impl PacketTranslator<ClientboundSetPlayerTeamPacket> for JavaSetPlayerTeamTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerTeamPacket) {
        log_team_packet(packet.action, packet.team_name.len(), packet.players.len());

        let changes_players = matches!(packet.action, TeamAction::AddPlayer | TeamAction::RemovePlayer);
        if changes_players && packet.players.is_empty() {
            return;
        }

        let update = session.world_cache().scoreboard_session().count_packet();
        let mut scoreboard = session.scoreboard();
        let prefix = packet.player_prefix.as_deref().unwrap_or_default();
        let suffix = packet.player_suffix.as_deref().unwrap_or_default();

        if packet.action == TeamAction::Create {
            let created = scoreboard.register_new_team(
                session,
                &packet.team_name,
                &packet.players,
                prefix,
                suffix,
                packet.name_tag_visibility,
                packet.color,
            );
            if !created {
                log_team_lookup_failure("register duplicate", packet.team_name.len());
            }
        } else {
            let Some(team) = scoreboard.team(&packet.team_name) else {
                log_team_lookup_failure("change missing", packet.team_name.len());
                return;
            };
            match packet.action {
                TeamAction::Update => team.update_properties(
                    &mut scoreboard,
                    session,
                    prefix,
                    suffix,
                    packet.name_tag_visibility,
                    packet.color,
                ),
                TeamAction::AddPlayer => team.add_entities(&mut scoreboard, session, &packet.players),
                TeamAction::RemovePlayer => team.remove_entities(&mut scoreboard, session, &packet.players),
                TeamAction::Remove | TeamAction::Create => scoreboard.remove_team(session, &packet.team_name),
            }
        }

        // Above the packet threshold the ScoreboardUpdater does it
        if update {
            scoreboard.on_update(session);
        }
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
