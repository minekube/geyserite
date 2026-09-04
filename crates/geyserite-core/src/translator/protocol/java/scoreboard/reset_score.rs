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
        let scoreboard = session.scoreboard();

        if let Some(ref objective_name) = packet.objective {
            // Reset score from specific objective
            if scoreboard.get_objective(objective_name).is_none() {
                log_reset_without_objective(
                    crate::privacy::runtime_detail(&packet.owner),
                    crate::privacy::runtime_detail(&session.username()),
                    objective_name.len(),
                );
                return;
            }

            scoreboard.reset_score(&packet.owner, Some(objective_name.as_str()));

            // Check if objective has a display slot and trigger update
            if let Some(obj) = scoreboard.get_objective(objective_name) {
                if obj.has_display_slot() {
                    scoreboard.on_update(session);
                }
            }
        } else {
            // Reset score from all objectives (player reset command)
            scoreboard.reset_score(&packet.owner, None);
            scoreboard.on_update(session);
        }

        log_score_reset(
            crate::privacy::runtime_detail(&packet.owner),
            packet.objective.as_deref().map_or(0, str::len),
        );
    }
}

pub(crate) fn log_reset_without_objective(
    owner: impl std::fmt::Display,
    player: impl std::fmt::Display,
    objective_len: usize,
) {
    tracing::debug!(
        "Tried to reset score {} for {} without objective (objective_len={})",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_specific_objective() {
        let packet = ClientboundResetScorePacket {
            owner: "Player1".to_string(),
            objective: Some("kills".to_string()),
        };

        assert_eq!(packet.owner, "Player1");
        assert!(packet.objective.is_some());
    }

    #[test]
    fn test_packet_all_objectives() {
        let packet = ClientboundResetScorePacket {
            owner: "Player1".to_string(),
            objective: None,
        };

        assert!(packet.objective.is_none());
    }
}
