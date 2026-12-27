//! Java set score translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//!
//! This translator handles setting score values for players/entities.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Display;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetScorePacket;

/// Translator for Java set score packets
pub struct JavaSetScoreTranslator;

impl PacketTranslator<ClientboundSetScorePacket> for JavaSetScoreTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetScorePacket) {
        let update = session.world_cache().scoreboard_session().count_packet();
        let mut scoreboard = session.scoreboard();

        if scoreboard.objective(&packet.objective).is_none() {
            log_score_without_objective(
                crate::privacy::runtime_detail(&packet.owner),
                crate::privacy::runtime_detail(&session.username()),
                packet.objective.len(),
            );
            return;
        }

        log_score_set(
            crate::privacy::runtime_detail(&packet.owner),
            packet.value,
            packet.objective.len(),
            packet.display.as_deref().map_or(0, str::len),
        );
        scoreboard.set_score(
            session,
            &packet.objective,
            &packet.owner,
            packet.value,
            packet.display.as_deref(),
            packet.number_format,
        );

        // Above the packet threshold the ScoreboardUpdater does it
        if update {
            scoreboard.on_update(session);
        }
    }
}

/// Production log boundary for score-owner and session identities.
pub(crate) fn log_score_without_objective(
    owner: impl Display,
    player: impl Display,
    objective_len: usize,
) {
    if !*crate::scoreboard::SHOW_SCOREBOARD_LOGS {
        return;
    }
    tracing::info!(
        "Tried to update score {} for {} without the existence of its requested objective (objective_len={})",
        owner,
        player,
        objective_len
    );
}

/// Score objective/display components remain metadata-only; owner identity is policy-gated.
pub(crate) fn log_score_set(
    owner: impl Display,
    value: i32,
    objective_len: usize,
    display_len: usize,
) {
    tracing::trace!(
        "Score set: {} = {} (objective_len={}, display_len={})",
        owner,
        value,
        objective_len,
        display_len
    );
}

impl JavaSetScoreTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetScoreTranslator {
    fn default() -> Self {
        Self::new()
    }
}
