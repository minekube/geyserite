//! Java set score translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//!
//! This translator handles setting score values for players/entities.

use crate::session::GeyserSession;
use crate::translator::text::convert_message_raw;
use crate::translator::PacketTranslator;
use std::fmt::Display;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetScorePacket;
use geyserite_protocol_java::packets::clientbound::NumberFormat;

/// The text that is shown instead of the score, if any
pub(super) fn fixed_format(format: Option<&NumberFormat>, locale: &str) -> Option<String> {
    match format {
        Some(NumberFormat::Fixed(text)) => Some(convert_message_raw(text, locale)),
        _ => None,
    }
}

/// Translator for Java set score packets
pub struct JavaSetScoreTranslator;

impl PacketTranslator<ClientboundSetScorePacket> for JavaSetScoreTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetScorePacket) {
        let scoreboard = session.scoreboard();
        let locale = session.locale();

        // Check if objective exists
        if scoreboard.get_objective(&packet.objective).is_none() {
            log_score_without_objective(
                crate::privacy::runtime_detail(&packet.owner),
                crate::privacy::runtime_detail(&session.username()),
                packet.objective.len(),
            );
            return;
        }

        // Set the score
        scoreboard.set_score(
            &packet.objective,
            &packet.owner,
            packet.value,
            packet.display.as_deref().map(|display| convert_message_raw(display, &locale)),
            fixed_format(packet.number_format.as_ref(), &locale),
        );

        // Check if objective has a display slot and trigger update
        if let Some(obj) = scoreboard.get_objective(&packet.objective) {
            if obj.has_display_slot() {
                scoreboard.on_update(session);
            }
        }

        log_score_set(
            crate::privacy::runtime_detail(&packet.owner),
            packet.value,
            packet.objective.len(),
            packet.display.as_deref().map_or(0, str::len),
        );
    }
}

/// Production log boundary for score-owner and session identities.
pub(crate) fn log_score_without_objective(
    owner: impl Display,
    player: impl Display,
    objective_len: usize,
) {
    tracing::debug!(
        "Tried to update score {} for {} without objective (objective_len={})",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetScorePacket {
            owner: "Player1".to_string(),
            objective: "kills".to_string(),
            value: 10,
            display: None,
            number_format: None,
        };

        assert_eq!(packet.owner, "Player1");
        assert_eq!(packet.objective, "kills");
        assert_eq!(packet.value, 10);
    }

    #[test]
    fn test_packet_with_display() {
        let packet = ClientboundSetScorePacket {
            owner: "Player1".to_string(),
            objective: "health".to_string(),
            value: 20,
            display: Some("❤❤❤❤❤❤❤❤❤❤".to_string()),
            number_format: None,
        };

        assert!(packet.display.is_some());
    }
}
