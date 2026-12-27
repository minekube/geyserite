//! Java reset score translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaResetScorePacket.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaResetScorePacket.java
//!
//! This translator handles removing scores for players/entities.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundResetScorePacket;

/// Translator for Java reset score packets
pub struct JavaResetScoreTranslator;

impl PacketTranslator<ClientboundResetScorePacket> for JavaResetScoreTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundResetScorePacket) {
        let update = session.world_cache().scoreboard_session().count_packet();
        let mut scoreboard = session.scoreboard();

        match &packet.objective {
            // No objective means all scores of that player (/scoreboard players reset <player>)
            None => scoreboard.reset_player_scores(&packet.owner),
            Some(objective) if scoreboard.objective(objective).is_none() => {
                log_reset_without_objective(
                    crate::privacy::runtime_detail(&packet.owner),
                    crate::privacy::runtime_detail(&session.username()),
                    objective.len(),
                );
                return;
            }
            Some(objective) => scoreboard.remove_score(objective, &packet.owner),
        }
        log_score_reset(
            crate::privacy::runtime_detail(&packet.owner),
            packet.objective.as_deref().map_or(0, str::len),
        );

        // Above the packet threshold the ScoreboardUpdater does it
        if update {
            scoreboard.on_update(session);
        }
    }
}

pub(crate) fn log_reset_without_objective(
    owner: impl std::fmt::Display,
    player: impl std::fmt::Display,
    objective_len: usize,
) {
    if !*crate::scoreboard::SHOW_SCOREBOARD_LOGS {
        return;
    }
    tracing::info!(
        "Tried to reset score {} for {} without the existence of its requested objective (objective_len={})",
        owner,
        player,
        objective_len
    );
}

/// The score holder is policy-gated; the free-form objective is metadata-only.
pub(crate) fn log_score_reset(owner: impl std::fmt::Display, objective_len: usize) {
    tracing::trace!("Score reset: {} (objective_len={})", owner, objective_len);
}

impl JavaResetScoreTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaResetScoreTranslator {
    fn default() -> Self {
        Self::new()
    }
}
