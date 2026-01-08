//! Java award stats translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java
//!
//! Handles statistics updates from the Java server.

use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol types for java_handler
pub use geyserite_protocol_java::packets::{
    ClientboundAwardStatsPacket, Statistic, StatisticCategory,
};

/// Translator for Java award stats packets
pub struct JavaAwardStatsTranslator;

impl PacketTranslator<ClientboundAwardStatsPacket> for JavaAwardStatsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAwardStatsPacket) {
        // Convert protocol statistics to session format
        // Both use StatisticCategory from the protocol crate (re-exported via util::statistics)
        let session_stats: HashMap<(StatisticCategory, i32), i32> = packet
            .statistics
            .into_iter()
            .map(|(stat, value)| ((stat.category, stat.stat_id), value))
            .collect();

        // Update session statistics
        session.update_statistics(session_stats);

        // If the player was waiting for statistics (opened stats menu), show it
        if session.is_waiting_for_statistics() {
            session.set_waiting_for_statistics(false);
            crate::util::statistics::build_and_send_statistics_menu(session);
        }

        tracing::trace!("Updated player statistics");
    }
}

impl JavaAwardStatsTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaAwardStatsTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_packet_creation() {
        let mut stats = HashMap::new();
        stats.insert(
            Statistic {
                category: StatisticCategory::Custom,
                stat_id: 1,
            },
            100,
        );

        let packet = ClientboundAwardStatsPacket { statistics: stats };
        assert_eq!(packet.statistics.len(), 1);
    }

    #[test]
    fn test_statistic_category() {
        assert_ne!(StatisticCategory::BreakBlock, StatisticCategory::CraftItem);
    }
}
