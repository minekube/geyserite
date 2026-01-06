//! Java update enabled features translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateEnabledFeaturesPacket.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateEnabledFeaturesPacket.java
//!
//! Handles enabled feature flags from the server (experiments, data packs, etc.).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Known feature flags
pub mod features {
    /// Minecart improvements experiment
    pub const MINECART_IMPROVEMENTS: &str = "minecart_improvements";
    /// Trade rebalance experiment
    pub const TRADE_REBALANCE: &str = "trade_rebalance";
    /// Redstone experiments
    pub const REDSTONE_EXPERIMENTS: &str = "redstone_experiments";
}

/// Java update enabled features packet
#[derive(Debug, Clone)]
pub struct ClientboundUpdateEnabledFeaturesPacket {
    /// Enabled feature flags
    pub features: Vec<String>,
}

/// Translator for Java update enabled features packets
pub struct JavaUpdateEnabledFeaturesTranslator;

impl PacketTranslator<ClientboundUpdateEnabledFeaturesPacket>
    for JavaUpdateEnabledFeaturesTranslator
{
    fn translate(&self, _session: &GeyserSession, packet: ClientboundUpdateEnabledFeaturesPacket) {
        // Check for experimental minecart logic
        let using_minecart_experiment = packet
            .features
            .iter()
            .any(|f| f == features::MINECART_IMPROVEMENTS);

        // TODO: session.set_using_experimental_minecart_logic(using_minecart_experiment);

        tracing::debug!(
            "Enabled features: {:?}, minecart experiment: {}",
            packet.features,
            using_minecart_experiment
        );
    }
}

impl JavaUpdateEnabledFeaturesTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaUpdateEnabledFeaturesTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundUpdateEnabledFeaturesPacket {
            features: vec![features::MINECART_IMPROVEMENTS.to_string()],
        };
        assert!(packet.features.contains(&features::MINECART_IMPROVEMENTS.to_string()));
    }

    #[test]
    fn test_empty_features() {
        let packet = ClientboundUpdateEnabledFeaturesPacket { features: vec![] };
        assert!(packet.features.is_empty());
    }
}
