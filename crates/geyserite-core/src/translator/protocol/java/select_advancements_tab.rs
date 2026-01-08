//! Java select advancements tab translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectAdvancementsTabTranslator.java
//!
//! Indicates that the client should open a particular advancement tab.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSelectAdvancementsTabPacket;

/// Translator for Java select advancements tab packets
pub struct JavaSelectAdvancementsTabTranslator;

impl PacketTranslator<ClientboundSelectAdvancementsTabPacket> for JavaSelectAdvancementsTabTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectAdvancementsTabPacket) {
        // Update the current advancement category in the cache
        session
            .advancements_cache()
            .set_current_advancement_category_id(packet.tab_id);

        tracing::trace!("Advancement tab selected");
    }
}

impl JavaSelectAdvancementsTabTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSelectAdvancementsTabTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSelectAdvancementsTabPacket {
            tab_id: Some("minecraft:story/root".to_string()),
        };
        assert_eq!(packet.tab_id, Some("minecraft:story/root".to_string()));
    }

    #[test]
    fn test_packet_with_none() {
        let packet = ClientboundSelectAdvancementsTabPacket { tab_id: None };
        assert!(packet.tab_id.is_none());
    }
}
