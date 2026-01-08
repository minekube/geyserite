//! Java set score translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetScoreTranslator.java
//!
//! This translator handles setting score values for players/entities.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetScorePacket;

/// Translator for Java set score packets
pub struct JavaSetScoreTranslator;

impl PacketTranslator<ClientboundSetScorePacket> for JavaSetScoreTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetScorePacket) {
        let scoreboard = session.scoreboard();

        // Check if objective exists
        if scoreboard.get_objective(&packet.objective).is_none() {
            tracing::debug!(
                "Tried to update score {} for {} without objective {}",
                packet.owner,
                session.username(),
                packet.objective
            );
            return;
        }

        // Set the score
        scoreboard.set_score(
            &packet.objective,
            &packet.owner,
            packet.value,
            packet.display.clone(),
        );

        // Check if objective has a display slot and trigger update
        if let Some(obj) = scoreboard.get_objective(&packet.objective) {
            if obj.has_display_slot() {
                scoreboard.on_update(session);
            }
        }

        tracing::trace!(
            "Score set: {} = {} in {} (display: {:?})",
            packet.owner,
            packet.value,
            packet.objective,
            packet.display
        );
    }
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
