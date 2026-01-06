//! Java set display objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//!
//! This translator handles setting which objective is displayed in a specific slot.

use crate::session::cache::ScoreboardPosition;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java set display objective packet
#[derive(Debug, Clone)]
pub struct ClientboundSetDisplayObjectivePacket {
    /// Display slot position
    pub position: ScoreboardPosition,
    /// Objective name to display (empty string to clear)
    pub objective_name: String,
}

/// Translator for Java set display objective packets
pub struct JavaSetDisplayObjectiveTranslator;

impl PacketTranslator<ClientboundSetDisplayObjectivePacket> for JavaSetDisplayObjectiveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetDisplayObjectivePacket) {
        let scoreboard = session.scoreboard();

        // Set the display slot for the objective
        scoreboard.display_objective(&packet.objective_name, packet.position);

        // Trigger update to send packets to Bedrock client
        scoreboard.on_update(session);

        tracing::debug!(
            "Display objective {:?} -> {:?}",
            packet.position,
            if packet.objective_name.is_empty() {
                "(cleared)"
            } else {
                &packet.objective_name
            }
        );
    }
}

impl JavaSetDisplayObjectiveTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetDisplayObjectiveTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetDisplayObjectivePacket {
            position: ScoreboardPosition::Sidebar,
            objective_name: "kills".to_string(),
        };

        assert_eq!(packet.position, ScoreboardPosition::Sidebar);
        assert_eq!(packet.objective_name, "kills");
    }

    #[test]
    fn test_clear_display() {
        let packet = ClientboundSetDisplayObjectivePacket {
            position: ScoreboardPosition::PlayerList,
            objective_name: String::new(),
        };

        assert!(packet.objective_name.is_empty());
    }
}
