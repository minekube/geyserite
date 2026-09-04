//! Java set display objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//!
//! This translator handles setting which objective is displayed in a specific slot.

use crate::session::cache::ScoreboardPosition;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::{
    ClientboundSetDisplayObjectivePacket, ScoreboardPosition as ProtocolScoreboardPosition,
};

/// Convert protocol scoreboard position to session cache position
fn convert_position(pos: ProtocolScoreboardPosition) -> ScoreboardPosition {
    match pos {
        ProtocolScoreboardPosition::PlayerList => ScoreboardPosition::PlayerList,
        ProtocolScoreboardPosition::Sidebar => ScoreboardPosition::Sidebar,
        ProtocolScoreboardPosition::BelowName => ScoreboardPosition::BelowName,
        // Team sidebars use TeamSidebar(color_index) where index is 0-15
        ProtocolScoreboardPosition::SidebarTeamBlack => ScoreboardPosition::TeamSidebar(0),
        ProtocolScoreboardPosition::SidebarTeamDarkBlue => ScoreboardPosition::TeamSidebar(1),
        ProtocolScoreboardPosition::SidebarTeamDarkGreen => ScoreboardPosition::TeamSidebar(2),
        ProtocolScoreboardPosition::SidebarTeamDarkAqua => ScoreboardPosition::TeamSidebar(3),
        ProtocolScoreboardPosition::SidebarTeamDarkRed => ScoreboardPosition::TeamSidebar(4),
        ProtocolScoreboardPosition::SidebarTeamDarkPurple => ScoreboardPosition::TeamSidebar(5),
        ProtocolScoreboardPosition::SidebarTeamGold => ScoreboardPosition::TeamSidebar(6),
        ProtocolScoreboardPosition::SidebarTeamGray => ScoreboardPosition::TeamSidebar(7),
        ProtocolScoreboardPosition::SidebarTeamDarkGray => ScoreboardPosition::TeamSidebar(8),
        ProtocolScoreboardPosition::SidebarTeamBlue => ScoreboardPosition::TeamSidebar(9),
        ProtocolScoreboardPosition::SidebarTeamGreen => ScoreboardPosition::TeamSidebar(10),
        ProtocolScoreboardPosition::SidebarTeamAqua => ScoreboardPosition::TeamSidebar(11),
        ProtocolScoreboardPosition::SidebarTeamRed => ScoreboardPosition::TeamSidebar(12),
        ProtocolScoreboardPosition::SidebarTeamLightPurple => ScoreboardPosition::TeamSidebar(13),
        ProtocolScoreboardPosition::SidebarTeamYellow => ScoreboardPosition::TeamSidebar(14),
        ProtocolScoreboardPosition::SidebarTeamWhite => ScoreboardPosition::TeamSidebar(15),
    }
}

/// Translator for Java set display objective packets
pub struct JavaSetDisplayObjectiveTranslator;

impl PacketTranslator<ClientboundSetDisplayObjectivePacket> for JavaSetDisplayObjectiveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetDisplayObjectivePacket) {
        let scoreboard = session.scoreboard();

        // Convert protocol position to session position
        let position = convert_position(packet.position);

        // Set the display slot for the objective
        scoreboard.display_objective(&packet.name, position);

        // Trigger update to send packets to Bedrock client
        scoreboard.on_update(session);

        log_display_objective(position, packet.name.len(), packet.name.is_empty());
    }
}

pub(crate) fn log_display_objective(
    position: impl Debug,
    objective_len: usize,
    cleared: bool,
) {
    tracing::debug!("Display objective position={position:?} objective_len={objective_len} cleared={cleared}");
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
            position: ProtocolScoreboardPosition::Sidebar,
            name: "kills".to_string(),
        };

        assert_eq!(packet.position, ProtocolScoreboardPosition::Sidebar);
        assert_eq!(packet.name, "kills");
    }

    #[test]
    fn test_clear_display() {
        let packet = ClientboundSetDisplayObjectivePacket {
            position: ProtocolScoreboardPosition::PlayerList,
            name: String::new(),
        };

        assert!(packet.name.is_empty());
    }

    #[test]
    fn test_position_conversion() {
        assert_eq!(
            convert_position(ProtocolScoreboardPosition::Sidebar),
            ScoreboardPosition::Sidebar
        );
        assert_eq!(
            convert_position(ProtocolScoreboardPosition::PlayerList),
            ScoreboardPosition::PlayerList
        );
        assert_eq!(
            convert_position(ProtocolScoreboardPosition::BelowName),
            ScoreboardPosition::BelowName
        );
        // Team sidebars
        assert_eq!(
            convert_position(ProtocolScoreboardPosition::SidebarTeamBlack),
            ScoreboardPosition::TeamSidebar(0)
        );
        assert_eq!(
            convert_position(ProtocolScoreboardPosition::SidebarTeamWhite),
            ScoreboardPosition::TeamSidebar(15)
        );
    }
}
