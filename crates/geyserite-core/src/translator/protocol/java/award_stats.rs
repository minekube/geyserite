//! Java award stats translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java
//!
//! Handles statistics updates from the Java server.

use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Statistic category
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatisticCategory {
    /// Blocks mined
    Mined,
    /// Items crafted
    Crafted,
    /// Items used
    Used,
    /// Items broken
    Broken,
    /// Items picked up
    PickedUp,
    /// Items dropped
    Dropped,
    /// Entities killed
    Killed,
    /// Killed by entities
    KilledBy,
    /// Custom statistics
    Custom,
}

/// A statistic entry
#[derive(Debug, Clone)]
pub struct Statistic {
    /// The category
    pub category: StatisticCategory,
    /// The statistic ID (item/block/entity ID or custom stat ID)
    pub stat_id: i32,
    /// The value
    pub value: i32,
}

/// Java award stats packet
#[derive(Debug, Clone)]
pub struct ClientboundAwardStatsPacket {
    /// Statistics map: (category, stat_id) -> value
    pub statistics: HashMap<(StatisticCategory, i32), i32>,
}

/// Translator for Java award stats packets
pub struct JavaAwardStatsTranslator;

impl PacketTranslator<ClientboundAwardStatsPacket> for JavaAwardStatsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAwardStatsPacket) {
        // Update session statistics
        session.update_statistics(packet.statistics);

        // If the player was waiting for statistics (opened stats menu), show it
        if session.is_waiting_for_statistics() {
            session.set_waiting_for_statistics(false);
            // TODO: Build and send statistics form to player
            // StatisticsUtils::build_and_send_statistics_menu(session);
            tracing::debug!("Statistics received, would show menu");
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

    #[test]
    fn test_packet_creation() {
        let mut stats = HashMap::new();
        stats.insert((StatisticCategory::Custom, 1), 100);

        let packet = ClientboundAwardStatsPacket { statistics: stats };
        assert_eq!(packet.statistics.len(), 1);
    }

    #[test]
    fn test_statistic_category() {
        assert_ne!(StatisticCategory::Mined, StatisticCategory::Crafted);
    }
}
