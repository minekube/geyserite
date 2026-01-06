//! Java block changed ack translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java
//!
//! Handles block prediction acknowledgements from the server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java block changed ack packet
#[derive(Debug, Clone)]
pub struct ClientboundBlockChangedAckPacket {
    /// Prediction sequence number being acknowledged
    pub sequence: i32,
}

/// Translator for Java block changed ack packets
pub struct JavaBlockChangedAckTranslator;

impl PacketTranslator<ClientboundBlockChangedAckPacket> for JavaBlockChangedAckTranslator {
    fn translate(&self, _session: &GeyserSession, packet: ClientboundBlockChangedAckPacket) {
        // End block predictions up to this sequence number
        // TODO: session.world_cache().end_predictions_up_to(packet.sequence);

        tracing::trace!("Block change ack for sequence {}", packet.sequence);
    }
}

impl JavaBlockChangedAckTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockChangedAckTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundBlockChangedAckPacket { sequence: 42 };
        assert_eq!(packet.sequence, 42);
    }
}
